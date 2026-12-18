/**
 * From words to entities: the names a reading holds are looked up in the index, and only what the index confirms
 * becomes a filter. Every lookup here is a free OpenAlex autocomplete (`index.server.ts`), kept a day.
 *
 * The rules' reading and the model's reading go through the same checks (`match.ts`):
 *
 *  - An institution is the first hit whose name the words name. Words a cue pointed at ("at …", the words before a
 *    lab's head, the model's slot) may name part of it ("berkeley"); words nobody cued are only offered as a
 *    suggestion, and only when they name it whole.
 *  - A person is looked up among the researchers OpenAlex has ever recorded at the institution, when there is one.
 *    One match is the person. Several are offered, unless one has five times the papers of the next. None there, but
 *    a match elsewhere, is offered as 'not-at-institution'. None anywhere is asked again by the name's beginnings, and
 *    researchers spelled nearly like it are offered. Offered is never applied.
 *  - A lab's words are the head's name, last, with an institution before it or after the lab word, and perhaps
 *    another person's name before the institution ("mahmoud johns hopkins kachibatola lab"). The head is the name at
 *    the lab word; the other person, when the index has them at the institution, narrows the list to the papers the
 *    two wrote together (`also`).
 *  - A name after a title, and a short question nobody cued, are read by `entities.server.ts`.
 *
 * One question makes at most `MAX_LOOKUPS` lookups for its names (`asker`).
 *
 * The words of a name leave the topic only when the name was confirmed. So "johns hopkins kachibatola lab", whose
 * head OpenAlex does not know, is still searched as those four words, with the institution reported as recognised and
 * the head as unmatched.
 */
import { ABSENT_STATUSES, orFallback } from '@/lib/errors/settle';
import { fieldById } from '../fields';
import { getResearcher } from '../openalex.server';
import type { InstitutionRef, Researcher } from '../types';
import { asker, couldBeNames, placeFor, readFree, readNamed, resolvePerson, type Ask, type PersonResult, type PlaceRun, type SequenceRead } from './entities.server';
import { institutionById, venueById, venueHits } from './index.server';
import { institutionMatch, nameWords, pickInstitution, pickPerson } from './match';
import type { ModelReading } from './model.server';
import { parseRules, topicOf, wordsOutside, type RuleReading, type Span, type SpanKind, type Word } from './rules';
import type { FilterKey, FilterSuggestion, FindReading, FindType, InstitutionCandidate, PersonCandidate, Understood, Unmatched } from './types';

export interface Explicit {
  institution?: string | undefined;
  author?: string | undefined;
  venue?: string | undefined;
}

export interface ResolvedEntity {
  id: string;
  name: string;
  /** The reader's words, null when the page passed the id. */
  text: string | null;
  from: 'query' | 'param';
}

export interface Resolved {
  reading: FindReading;
  /** The words to search once confirmed names and constraints are out. */
  topic: string;
  institution: (ResolvedEntity & { ref: InstitutionRef }) | null;
  person: (ResolvedEntity & { role: 'head' | 'author'; record: Researcher | null }) | null;
  /** A second person the words name beside the lab's head: the list is the papers the two wrote together. */
  also: ResolvedEntity | null;
  venue: ResolvedEntity | null;
  /** Institutions and people the index confirmed but that are not applied (their words stayed in the topic). */
  recognised: Understood[];
  unmatched: Unmatched[];
  suggestions: FilterSuggestion[];
  /** True when every name the reading holds was confirmed (or it holds none). */
  complete: boolean;
  /** Whether any entity was confirmed from the reader's words. */
  found: boolean;
}

const CONSTRAINT_KINDS: ReadonlySet<SpanKind> = new Set<SpanKind>(['years', 'sort', 'oa', 'type', 'field', 'noise']);

async function resolveInstitution(text: string, level: 'exact' | 'partial', ask: Ask) {
  return pickInstitution(text, await ask.institution(text), level);
}

async function resolveVenue(text: string): Promise<{ id: string; name: string } | null> {
  const want = nameWords(text).join(' ');
  const hits = await venueHits(text);
  return hits.find((h) => nameWords(h.name).join(' ') === want) ?? hits.find((h) => institutionMatch(text, h.name) === 'exact') ?? null;
}

const refOf = (hit: { id: string; name: string }): InstitutionRef => ({ id: hit.id, name: hit.name, country: null });

/** The offer below asks for at most four runs of words, on its own count. */
const SUGGEST_LOOKUPS = 4;

/** An institution named whole by the first or last two or three words of the topic, offered and never applied. */
async function suggestInstitution(topic: string, ask: Ask): Promise<FilterSuggestion[]> {
  const words = topic.split(/\s+/).filter(Boolean);
  if (words.length < 3) return [];
  const grams = [...new Set([words.slice(0, 3), words.slice(0, 2), words.slice(-3), words.slice(-2)].map((g) => g.join(' ')))];
  for (const text of grams) {
    if (nameWords(text).length < 2) continue;
    const hit = await resolveInstitution(text, 'exact', ask);
    if (hit) return [{ kind: 'institution', id: hit.id, name: hit.name, text }];
  }
  return [];
}

interface Slots {
  institution: Resolved['institution'];
  person: Resolved['person'];
  also: Resolved['also'];
  /** The words of the second person, whether or not the index settled on one. */
  alsoText: string | null;
  venue: Resolved['venue'];
  recognised: Understood[];
  unmatched: Unmatched[];
  /** Entity spans whose words were confirmed and leave the topic. */
  cut: Span[];
  /** The spans of a name that was offered and not applied: they leave the topic when the reader settles it. */
  held: Span[];
  /** Words of a lab span that were neither institution nor head. */
  rest: string;
  complete: boolean;
}

const emptySlots = (): Slots => ({ institution: null, person: null, also: null, alsoText: null, venue: null, recognised: [], unmatched: [], cut: [], held: [], rest: '', complete: true });

const personSlot = (p: PersonCandidate, text: string, role: 'head' | 'author'): NonNullable<Resolved['person']> => ({ id: p.id, name: p.name, text, from: 'query', role, record: null });

const placeSlot = (hit: InstitutionCandidate, text: string): NonNullable<Resolved['institution']> => ({ id: hit.id, name: hit.name, text, from: 'query', ref: refOf(hit) });
const recognisedPlace = (hit: InstitutionCandidate, text: string): Understood => ({ kind: 'institution', status: 'recognised', text, value: hit.name, id: hit.id, from: 'query' });
const spanOf = (words: readonly Word[], from: number, to: number, kind: SpanKind): Span[] => {
  const first = words[from];
  const last = words[to - 1];
  return first && last ? [{ start: first.start, end: last.end, kind }] : [];
};

/** How many runs of the words before a lab word are tried as its institution. */
const LAB_PLACE_TRIES = 6;

/**
 * A lab: the head is the last one to three words before the lab word. An institution may stand before the head
 * (with another person's name before it) or after the lab word. Named in part, an institution counts only when the
 * head is on record there.
 */
async function labSlots(s: Slots, lab: NonNullable<RuleReading['lab']>, labSpan: Span[], ask: Ask): Promise<void> {
  const B = lab.before;
  const n = B.length;
  const text = (from: number, to: number) => B.slice(from, to).join(' ');

  // ── where ────────────────────────────────────────────────────────────────
  let place: { hit: InstitutionCandidate; text: string; headFrom: number | null; lead: number; cut: Span[] } | null = null;
  if (!s.institution) {
    let tries = 0;
    search: for (let k = 1; k <= Math.min(3, n - 1); k++) {
      // Up to three words before the institution are another person's name.
      for (let lead = 0; lead < n - k && lead <= 3; lead++) {
        if (n - k - lead > 4) continue;
        if (tries++ >= LAB_PLACE_TRIES) break search;
        const words = text(lead, n - k);
        const found = await placeFor(words, [text(n - k, n)], ask);
        if (!found) continue;
        place = { hit: found.hit, text: words, headFrom: n - k, lead, cut: [] };
        break search;
      }
    }
    for (let len = Math.min(3, lab.after.length); !place && len >= 1; len--) {
      const words = lab.after.slice(0, len).map((w) => w.text).join(' ');
      const found = await placeFor(words, n >= 2 ? [text(n - 1, n), text(n - 2, n)] : [text(n - 1, n)], ask);
      if (found) place = { hit: found.hit, text: words, headFrom: null, lead: 0, cut: spanOf(lab.after, 0, len, 'institution') };
    }
  }
  const at = place?.hit.id ?? s.institution?.id ?? null;

  // ── the head ─────────────────────────────────────────────────────────────
  let head: PersonResult | null = null;
  let headText = '';
  let restTo = 0;
  if (place?.headFrom != null) {
    headText = text(place.headFrom, n);
    head = await resolvePerson(headText, at, ask);
    restTo = place.lead;
  } else {
    // The longest name first. Several candidates for a name is an answer worth showing; "nobody" only for the shortest.
    for (let k = Math.min(3, n); k >= 1; k--) {
      headText = text(n - k, n);
      head = await resolvePerson(headText, at, ask, false);
      restTo = n - k;
      if (head.status === 'one' || head.report.reason !== 'none') break;
    }
    // Nobody of that name: ask once more by its beginnings, for researchers spelled nearly like it.
    if (head?.status === 'unmatched' && head.report.reason === 'none') head = await resolvePerson(headText, at, ask);
  }
  if (!head) return;

  // ── another person, named before the institution or the head ────────────
  let rest = text(0, restTo);
  let other: PersonResult | null = null;
  if (at && restTo >= 1 && restTo <= 3) {
    const pick = pickPerson(rest, await ask.person(rest, at));
    if (pick.status === 'one') other = { status: 'one', person: pick.person };
    else if (pick.status === 'several') other = { status: 'unmatched', report: { kind: 'person', text: rest, reason: 'several', people: pick.people } };
    if (other) {
      s.alsoText = rest;
      rest = '';
    }
  }

  if (head.status === 'one') {
    if (place) s.institution = placeSlot(place.hit, place.text);
    s.person = personSlot(head.person, headText, 'head');
    s.cut.push(...labSpan, ...(place?.cut ?? []));
    s.rest = rest;
    if (other?.status === 'one') s.also = { id: other.person.id, name: other.person.name, text: s.alsoText, from: 'query' };
  } else {
    // A bare "group" or "team" whose word the index knows nowhere was not a lab: the words are a topic.
    if (lab.weak && !at && head.report.reason === 'none') {
      s.alsoText = null;
      return;
    }
    // The head is not confirmed, so the lab's words stay in the topic and nothing is applied.
    if (place) s.recognised.push(recognisedPlace(place.hit, place.text));
    s.unmatched.push(head.report);
    s.complete = false;
    if (other?.status === 'one') s.recognised.push({ kind: 'person', status: 'recognised', text: s.alsoText, value: other.person.name, id: other.person.id, from: 'query' });
  }
  if (other?.status === 'unmatched') {
    s.unmatched.push(other.report);
    s.complete = false;
  }
}

/** Put what `readNamed` or `readFree` found into the slots. `lead`: where the cue's own words begin (a title). */
function sequenceSlots(s: Slots, read: SequenceRead, words: readonly Word[], role: 'head' | 'author', strong: boolean, lead: Span | null): void {
  const placeCut = (run: PlaceRun) => spanOf(words, run.from, run.to, 'institution');
  const { institution, second, person } = read;
  if (person) {
    const name = spanOf(words, person.from, person.to, role === 'head' ? 'lab' : 'person');
    const own = name[0];
    const spans = [...(own && lead ? [{ ...own, start: Math.min(own.start, lead.start) }] : name), ...(institution ? placeCut(institution) : [])];
    if (person.result.status === 'one') {
      if (institution) s.institution = placeSlot(institution.hit, institution.text);
      s.person = personSlot(person.result.person, person.text, role);
      s.cut.push(...spans);
      return;
    }
    if (!strong && person.result.report.reason === 'none') return;
    if (institution) s.recognised.push(recognisedPlace(institution.hit, institution.text));
    s.unmatched.push(person.result.report);
    s.held.push(...spans);
    s.complete = false;
    return;
  }
  if (institution && !second) {
    s.institution = placeSlot(institution.hit, institution.text);
    s.cut.push(...placeCut(institution));
    return;
  }
  if (institution && second) {
    // Two institutions: the smaller is the one meant ("MIT CSAIL"); the other is said, and can be applied instead.
    const [use, hold] = institution.hit.works <= second.hit.works ? [institution, second] : [second, institution];
    s.institution = placeSlot(use.hit, use.text);
    s.recognised.push(recognisedPlace(hold.hit, hold.text));
    s.cut.push(...placeCut(use), ...placeCut(hold));
  }
}

/** Resolve the names the rules cued. A weak cue the index does not know is not a name: its words stay in the topic. */
async function slotsFromRules(rules: RuleReading, q: string, ask: Ask): Promise<Slots> {
  const s = emptySlots();
  const span = (kind: SpanKind) => rules.spans.filter((x) => x.kind === kind);

  if (rules.institution) {
    const hit = await resolveInstitution(rules.institution.text, 'partial', ask);
    if (hit) {
      s.institution = placeSlot(hit, rules.institution.text);
      s.cut.push(...span('institution'));
    } else if (rules.institution.strong) {
      s.unmatched.push({ kind: 'institution', text: rules.institution.text, reason: 'none' });
      s.complete = false;
    }
  }
  if (rules.venue) {
    const hit = await resolveVenue(rules.venue.text);
    if (hit) {
      s.venue = { ...hit, text: rules.venue.text, from: 'query' };
      s.cut.push(...span('venue'));
    } else {
      s.unmatched.push({ kind: 'venue', text: rules.venue.text, reason: 'none' });
      s.complete = false;
    }
  }

  if (rules.lab) await labSlots(s, rules.lab, span('lab'), ask);
  else if (rules.person) {
    const role = rules.person.head ? 'head' : 'author';
    const own = span(rules.person.head ? 'lab' : 'person');
    const words = rules.person.words;
    if (words && words.length > 1 && !s.institution) {
      // A title or "lab of": the name begins the words, and an institution or a topic may follow it.
      const first = words[0];
      const lead = own.find((x) => first && x.start <= first.start && x.end >= first.end) ?? null;
      sequenceSlots(s, await readNamed(words.map((w) => w.text), ask), words, role, rules.person.strong, lead);
    } else {
      const person = await resolvePerson(rules.person.text, s.institution?.id ?? null, ask);
      if (person.status === 'one') {
        s.person = personSlot(person.person, rules.person.text, role);
        s.cut.push(...own);
      } else if (rules.person.strong || person.report.reason !== 'none') {
        s.unmatched.push(person.report);
        s.complete = false;
      }
    }
  } else if (!rules.institution) {
    // No name was cued. The words left once the constraints are out ("hinton toronto since 2020" leaves two) may
    // still be only names: the same test as for a question with no constraint, applied to what is left.
    const words = wordsOutside(q, rules.spans);
    if (couldBeNames(words.map((w) => w.text))) {
      const read = await readFree(words.map((w) => w.text), ask);
      if (read) sequenceSlots(s, read, words, 'author', false, null);
    }
  }
  return s;
}

/** Resolve the names the model sorted out. Every one must be confirmed, or the reading is not applied. */
async function slotsFromModel(model: ModelReading, ask: Ask): Promise<Slots> {
  const s = emptySlots();
  const instText = model.institutions[0];
  if (instText) {
    const hit = await resolveInstitution(instText, 'partial', ask);
    if (hit) s.institution = placeSlot(hit, instText);
    else {
      s.unmatched.push({ kind: 'institution', text: instText, reason: 'none' });
      s.complete = false;
    }
  }
  const who = model.people[0];
  if (who) {
    const person = await resolvePerson(who.name, s.institution?.id ?? null, ask);
    if (person.status === 'one') s.person = personSlot(person.person, who.name, who.role === 'head' || model.intent === 'lab' ? 'head' : 'author');
    else {
      s.unmatched.push(person.report);
      s.complete = false;
    }
  }
  if (model.venue) {
    const hit = await resolveVenue(model.venue);
    if (hit) s.venue = { ...hit, text: model.venue, from: 'query' };
    else {
      s.unmatched.push({ kind: 'venue', text: model.venue, reason: 'none' });
      s.complete = false;
    }
  }
  return s;
}

/**
 * The most time one question may spend settling its names. Every lookup is a free autocomplete kept a day, but a slow
 * index would otherwise hold the whole answer; past this the question is searched by its words.
 */
export const NAME_DEADLINE_MS = 2500;

/** A race against the deadline: the work's value, or null once the time is out. */
export type Within = <T>(work: Promise<T>) => Promise<T | null>;

function deadlineOf(ms: number) {
  const until = Date.now() + ms;
  const within: Within = async (work) => {
    const left = Math.max(0, until - Date.now());
    let timer: ReturnType<typeof setTimeout> | undefined;
    let out = false;
    const late = new Promise<null>((done) => {
      timer = setTimeout(() => {
        out = true;
        done(null);
      }, left);
    });
    try {
      return await Promise.race([work, late]);
    } finally {
      if (timer) clearTimeout(timer);
      // The lookups still in flight finish into the day's cache; a failure after the deadline is not the reader's.
      if (out) void orFallback(work, undefined, { source: 'rmh-research:find-late', expect: [...ABSENT_STATUSES, 429, 502, 503, 504] });
    }
  };
  return within;
}

/** What the words said when the names could not be settled in time: each cued name stays in the words, said as such. */
function keywordSlots(rules: RuleReading): Slots {
  const s = emptySlots();
  const keep = (kind: 'institution' | 'person' | 'venue', text: string | null | undefined) => {
    if (text) s.recognised.push({ kind, status: 'keyword', text, value: text, id: null, from: 'query' });
  };
  keep('institution', rules.institution?.text);
  keep('venue', rules.venue?.text);
  keep('person', rules.person?.text ?? rules.lab?.before.join(' '));
  return s;
}

export interface ResolveInput {
  q: string;
  rules: RuleReading;
  /** The model's reading, when one was made and passed validation. */
  model: ModelReading | null;
  explicit: Explicit;
  drop: ReadonlySet<FilterKey>;
  now: Date;
  /** The deadline for the name lookups, in milliseconds. Tests shorten it. */
  deadlineMs?: number;
}

/**
 * Resolve a reading. With a model reading that names entities, those are tried first; if any is not confirmed the
 * rules' reading is resolved instead and the model's unconfirmed names are reported with it (`complete: false`).
 */
export async function resolve(input: ResolveInput): Promise<Resolved & { usedModel: boolean; modelUnconfirmed: boolean; late: boolean; within: Within }> {
  const { q, rules, model, explicit, drop } = input;
  const modelNames = !!model && (model.people.length > 0 || model.institutions.length > 0 || !!model.venue);
  const within = deadlineOf(input.deadlineMs ?? NAME_DEADLINE_MS);
  let late = false;

  let slots: Slots | null = null;
  let usedModel = false;
  let modelUnconfirmed = false;
  let extraUnmatched: Unmatched[] = [];
  if (model && modelNames) {
    const tried = await within(slotsFromModel(model, asker()));
    if (!tried) {
      modelUnconfirmed = true;
      late = true;
    } else if (tried.complete) {
      slots = tried;
      usedModel = true;
    } else {
      modelUnconfirmed = true;
      extraUnmatched = tried.unmatched;
    }
  }
  const ask = asker();
  if (!slots) {
    const read = rules.literal ? emptySlots() : await within(slotsFromRules(rules, q, ask));
    if (!read) late = true;
    slots = read ?? keywordSlots(rules);
  }

  // ── constraints: the rules' exact reading first, the model's where the rules found none ─────────────────────────
  const fill = model && (usedModel || (!modelNames && model.topic)) ? model : null;
  if (fill && !modelNames) usedModel = true;
  const years = rules.years.from != null || rules.years.to != null ? rules.years : (fill?.years ?? { from: null, to: null });
  const type: FindType | null = rules.type ?? fill?.type ?? null;
  const openAccess = rules.openAccess || (fill?.openAccess ?? false);
  const sort = rules.sort ?? fill?.sort ?? null;
  const field = rules.field ?? fill?.field ?? null;

  // ── the topic ────────────────────────────────────────────────────────────
  let topic: string;
  if (usedModel && model) {
    // The model's topic may still hold a constraint's words: the rules take them out.
    topic = model.topic ? topicOf(model.topic, parseRules(model.topic, input.now).spans, CONSTRAINT_KINDS) : '';
  } else {
    const cut = [...rules.spans.filter((s) => CONSTRAINT_KINDS.has(s.kind)), ...slots.cut];
    topic = [slots.rest, topicOf(q, cut)].filter(Boolean).join(' ');
  }

  // ── filters the page passed by id replace what the words said ────────────
  let { institution, person, also, venue } = slots;
  const unmatched = [...slots.unmatched];
  // An id in the address that the index does not know: said to the reader, and left out of the filters.
  const unknownIds: Unmatched[] = [];
  for (const u of extraUnmatched) if (!unmatched.some((x) => x.kind === u.kind && x.text === u.text)) unmatched.push(u);

  if (explicit.institution) {
    const ref = await institutionById(explicit.institution);
    if (ref?.id) {
      // The page applied a suggestion: its words leave the topic.
      if (!institution) {
        const offered = ((await within(suggestInstitution(topic, asker(SUGGEST_LOOKUPS)))) ?? []).find((s) => s.id === ref.id);
        if (offered) topic = topic.replace(new RegExp(`\\s*${offered.text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*`, 'i'), ' ').trim();
      }
      institution = { id: ref.id, name: ref.name, text: institution?.id === ref.id ? institution.text : null, from: 'param', ref };
    } else unknownIds.push({ kind: 'institution', text: explicit.institution, reason: 'unknown-id' });
  }
  if (explicit.author) {
    const record = await getResearcher(explicit.author);
    if (record) {
      const role = person?.role ?? (rules.lab || rules.person?.head || model?.intent === 'lab' ? 'head' : 'author');
      const waitingPlace = () => {
        // The institution the words named was waiting on a person: it applies now.
        const waiting = slots.recognised.findIndex((r) => r.kind === 'institution' && r.id);
        const held = slots.recognised[waiting];
        if (!institution && held?.id) {
          institution = { id: held.id, name: held.value, text: held.text, from: 'query', ref: { id: held.id, name: held.value, country: null } };
          slots.recognised.splice(waiting, 1);
        }
      };
      const settledTopic = () => {
        if (usedModel) return;
        const { cut, held } = slots;
        const constraints = rules.spans.filter((s) => CONSTRAINT_KINDS.has(s.kind));
        // A run of words that began with the name gives up only the name and its institution; a cue gives up its span.
        if (held.length) topic = topicOf(q, [...constraints, ...cut, ...held]);
        else if (rules.lab || rules.person) topic = topicOf(q, rules.spans.filter((s) => CONSTRAINT_KINDS.has(s.kind) || s.kind === 'lab' || s.kind === 'person' || cut.includes(s)));
      };
      // Which name the reader chose for: the one whose candidates hold this researcher, else the first one open.
      const offeredAt = unmatched.findIndex((u) => u.kind === 'person' && u.people?.some((p) => p.id === record.id));
      const knownAt = slots.recognised.findIndex((r) => r.kind === 'person' && r.id === record.id);
      const second = knownAt >= 0 || (offeredAt >= 0 && unmatched[offeredAt]?.text === slots.alsoText);
      if (second) {
        // The lab's other person. Beside a confirmed head the two are both applied; without one, this is the author.
        if (offeredAt >= 0) unmatched.splice(offeredAt, 1);
        if (knownAt >= 0) slots.recognised.splice(knownAt, 1);
        if (person) also = { id: record.id, name: record.name, text: slots.alsoText, from: 'param' };
        else {
          settledTopic();
          waitingPlace();
          person = { id: record.id, name: record.name, text: slots.alsoText, from: 'param', role: 'author', record };
        }
      } else {
        // The reader chose among the candidates for a name: that name is settled, and its words leave the topic.
        const chosenFor = offeredAt >= 0 ? offeredAt : unmatched.findIndex((u) => u.kind === 'person');
        if (chosenFor >= 0) {
          unmatched.splice(chosenFor, 1);
          settledTopic();
          waitingPlace();
        }
        person = { id: record.id, name: record.name, text: person?.id === record.id ? person.text : null, from: 'param', role, record };
      }
    } else unknownIds.push({ kind: 'person', text: explicit.author, reason: 'unknown-id' });
  }
  if (explicit.venue) {
    const v = await venueById(explicit.venue);
    if (v) venue = { ...v, text: venue?.id === v.id ? venue.text : null, from: 'param' };
    else unknownIds.push({ kind: 'venue', text: explicit.venue, reason: 'unknown-id' });
  }
  if (drop.has('institution') && institution?.from === 'query') institution = null;
  if (drop.has('person') && person?.from === 'query') person = null;
  if (drop.has('venue') && venue?.from === 'query') venue = null;
  if ((drop.has('coauthor') && also?.from === 'query') || !person || also?.id === person.id) also = null;

  const found = [institution, person, venue].some((e) => e?.from === 'query');
  const suggestions = !institution && !usedModel && !rules.literal && !drop.has('institution') ? ((await within(suggestInstitution(topic, asker(SUGGEST_LOOKUPS)))) ?? []) : [];

  const reading: FindReading = {
    intent: person ? (person.role === 'head' ? 'lab' : 'person') : institution ? 'institution' : 'papers',
    topic,
    people: person ? [{ name: person.text ?? person.name, role: person.role }, ...(also ? [{ name: also.text ?? also.name, role: 'author' as const }] : [])] : unmatched.filter((u) => u.kind === 'person').map((u) => ({ name: u.text, role: rules.lab || rules.person?.head ? ('head' as const) : ('author' as const) })).slice(0, 2),
    institutions: institution ? [institution.text ?? institution.name] : [...slots.recognised.filter((r) => r.kind === 'institution').map((r) => r.text ?? r.value), ...unmatched.filter((u) => u.kind === 'institution').map((u) => u.text)].slice(0, 2),
    venue: venue ? (venue.text ?? venue.name) : null,
    field: drop.has('field') ? null : fieldById(field) ? field : null,
    years: drop.has('years') ? { from: null, to: null } : years,
    type: drop.has('type') ? null : type,
    openAccess: drop.has('oa') ? false : openAccess,
    sort: drop.has('sort') ? null : sort,
  };

  return {
    reading,
    topic,
    institution,
    person,
    also,
    venue,
    recognised: slots.recognised,
    unmatched: [...unmatched, ...unknownIds],
    suggestions,
    complete: unmatched.length === 0,
    found,
    usedModel,
    modelUnconfirmed,
    late,
    within,
  };
}
