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
 *  - A lab's words are split by trying the longest institution first (`labSplits`).
 *
 * The words of a name leave the topic only when the name was confirmed. So "johns hopkins kachibatola lab", whose
 * head OpenAlex does not know, is still searched as those four words, with the institution reported as recognised and
 * the head as unmatched.
 */
import { fieldById } from '../fields';
import { getResearcher } from '../openalex.server';
import type { InstitutionRef, Researcher } from '../types';
import { institutionById, institutionHits, personHits, venueById, venueHits } from './index.server';
import { institutionMatch, nameWords, pickInstitution, pickPerson, spelledLike, spellingProbes } from './match';
import type { ModelReading } from './model.server';
import { labSplits, parseRules, topicOf, type RuleReading, type Span, type SpanKind } from './rules';
import type { FilterKey, FilterSuggestion, FindReading, FindType, PersonCandidate, Understood, Unmatched } from './types';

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
  venue: ResolvedEntity | null;
  /** Institutions the index confirmed but that are not applied (their words stayed in the topic). */
  recognised: Understood[];
  unmatched: Unmatched[];
  suggestions: FilterSuggestion[];
  /** True when every name the reading holds was confirmed (or it holds none). */
  complete: boolean;
  /** Whether any entity was confirmed from the reader's words. */
  found: boolean;
}

const CONSTRAINT_KINDS: ReadonlySet<SpanKind> = new Set<SpanKind>(['years', 'sort', 'oa', 'type', 'field', 'noise']);

type PersonResult =
  | { status: 'one'; person: PersonCandidate }
  | { status: 'unmatched'; report: Unmatched };

async function resolveInstitution(text: string, level: 'exact' | 'partial') {
  return pickInstitution(text, await institutionHits(text), level);
}

/** Look a name up, among the institution's researchers when there is one. See the module comment for the order. */
export async function resolvePerson(text: string, institutionId: string | null, probe = true): Promise<PersonResult> {
  const pick = pickPerson(text, await personHits(text, institutionId));
  if (pick.status === 'one') return { status: 'one', person: pick.person };
  if (pick.status === 'several') return { status: 'unmatched', report: { kind: 'person', text, reason: 'several', people: pick.people } };
  if (institutionId) {
    const elsewhere = pickPerson(text, await personHits(text, null));
    const people = elsewhere.status === 'one' ? [elsewhere.person, ...elsewhere.others] : elsewhere.status === 'several' ? elsewhere.people : [];
    if (people.length) return { status: 'unmatched', report: { kind: 'person', text, reason: 'not-at-institution', people } };
  }
  const near = new Map<string, PersonCandidate>();
  for (const start of probe ? spellingProbes(text) : []) {
    for (const hit of await personHits(start, institutionId)) if (spelledLike(text, hit.name)) near.set(hit.id, hit);
  }
  const people = [...near.values()].sort((a, b) => b.works - a.works).slice(0, 5);
  return { status: 'unmatched', report: { kind: 'person', text, reason: 'none', ...(people.length ? { people } : {}) } };
}

async function resolveVenue(text: string): Promise<{ id: string; name: string } | null> {
  const want = nameWords(text).join(' ');
  const hits = await venueHits(text);
  return hits.find((h) => nameWords(h.name).join(' ') === want) ?? hits.find((h) => institutionMatch(text, h.name) === 'exact') ?? null;
}

const refOf = (hit: { id: string; name: string }): InstitutionRef => ({ id: hit.id, name: hit.name, country: null });

/** An institution named whole by the first or last two or three words of the topic, offered and never applied. */
async function suggestInstitution(topic: string): Promise<FilterSuggestion[]> {
  const words = topic.split(/\s+/).filter(Boolean);
  if (words.length < 3) return [];
  const grams = [...new Set([words.slice(0, 3), words.slice(0, 2), words.slice(-3), words.slice(-2)].map((g) => g.join(' ')))];
  for (const text of grams) {
    if (nameWords(text).length < 2) continue;
    const hit = await resolveInstitution(text, 'exact');
    if (hit) return [{ kind: 'institution', id: hit.id, name: hit.name, text }];
  }
  return [];
}

interface Slots {
  institution: Resolved['institution'];
  person: Resolved['person'];
  venue: Resolved['venue'];
  recognised: Understood[];
  unmatched: Unmatched[];
  /** Entity spans whose words were confirmed and leave the topic. */
  cut: Span[];
  /** Words of a lab span that were neither institution nor head. */
  rest: string;
  complete: boolean;
}

const emptySlots = (): Slots => ({ institution: null, person: null, venue: null, recognised: [], unmatched: [], cut: [], rest: '', complete: true });

const personSlot = (p: PersonCandidate, text: string, role: 'head' | 'author'): NonNullable<Resolved['person']> => ({ id: p.id, name: p.name, text, from: 'query', role, record: null });

/** Resolve the names the rules cued. A weak cue the index does not know is not a name: its words stay in the topic. */
async function slotsFromRules(rules: RuleReading): Promise<Slots> {
  const s = emptySlots();
  const span = (kind: SpanKind) => rules.spans.filter((x) => x.kind === kind);

  if (rules.institution) {
    const hit = await resolveInstitution(rules.institution.text, 'partial');
    if (hit) {
      s.institution = { id: hit.id, name: hit.name, text: rules.institution.text, from: 'query', ref: refOf(hit) };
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

  if (rules.lab) {
    let settled = false;
    const splits = labSplits(rules.lab.before);
    for (const split of splits.filter((x) => x.institution)) {
      const hit = await resolveInstitution(split.institution as string, 'partial');
      if (!hit) continue;
      settled = true;
      const inst = { id: hit.id, name: hit.name, text: split.institution, from: 'query' as const, ref: refOf(hit) };
      const person = await resolvePerson(split.person, hit.id);
      if (person.status === 'one') {
        s.institution = inst;
        s.person = personSlot(person.person, split.person, 'head');
        s.cut.push(...span('lab'));
      } else {
        // The head is not confirmed, so the lab's words stay in the topic and the institution is not applied.
        s.recognised.push({ kind: 'institution', status: 'recognised', text: split.institution, value: hit.name, id: hit.id, from: 'query' });
        s.unmatched.push(person.report);
        s.complete = false;
      }
      break;
    }
    if (!settled) {
      let last: Unmatched | null = null;
      for (const split of splits.filter((x) => !x.institution)) {
        const person = await resolvePerson(split.person, s.institution?.id ?? null, false);
        if (person.status === 'one') {
          s.person = personSlot(person.person, split.person, 'head');
          s.cut.push(...span('lab'));
          s.rest = split.rest;
          last = null;
          break;
        }
        // Several candidates for a split is an answer worth showing; "nobody" is kept only for the shortest name.
        last = person.report;
        if (person.report.reason !== 'none') break;
      }
      if (last?.reason === 'none') {
        // Nobody of that name: ask once more by its beginnings, for researchers spelled nearly like it.
        const again = await resolvePerson(last.text, s.institution?.id ?? null);
        if (again.status === 'unmatched') last = again.report;
      }
      if (last) {
        s.unmatched.push(last);
        s.complete = false;
      }
    }
  } else if (rules.person) {
    const person = await resolvePerson(rules.person.text, s.institution?.id ?? null);
    if (person.status === 'one') {
      s.person = personSlot(person.person, rules.person.text, rules.person.head ? 'head' : 'author');
      s.cut.push(...span(rules.person.head ? 'lab' : 'person'));
    } else if (rules.person.strong || person.report.reason !== 'none') {
      s.unmatched.push(person.report);
      s.complete = false;
    }
  }
  return s;
}

/** Resolve the names the model sorted out. Every one must be confirmed, or the reading is not applied. */
async function slotsFromModel(model: ModelReading): Promise<Slots> {
  const s = emptySlots();
  const instText = model.institutions[0];
  if (instText) {
    const hit = await resolveInstitution(instText, 'partial');
    if (hit) s.institution = { id: hit.id, name: hit.name, text: instText, from: 'query', ref: refOf(hit) };
    else {
      s.unmatched.push({ kind: 'institution', text: instText, reason: 'none' });
      s.complete = false;
    }
  }
  const who = model.people[0];
  if (who) {
    const person = await resolvePerson(who.name, s.institution?.id ?? null);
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

export interface ResolveInput {
  q: string;
  rules: RuleReading;
  /** The model's reading, when one was made and passed validation. */
  model: ModelReading | null;
  explicit: Explicit;
  drop: ReadonlySet<FilterKey>;
  now: Date;
}

/**
 * Resolve a reading. With a model reading that names entities, those are tried first; if any is not confirmed the
 * rules' reading is resolved instead and the model's unconfirmed names are reported with it (`complete: false`).
 */
export async function resolve(input: ResolveInput): Promise<Resolved & { usedModel: boolean; modelUnconfirmed: boolean }> {
  const { q, rules, model, explicit, drop } = input;
  const modelNames = !!model && (model.people.length > 0 || model.institutions.length > 0 || !!model.venue);

  let slots: Slots | null = null;
  let usedModel = false;
  let modelUnconfirmed = false;
  let extraUnmatched: Unmatched[] = [];
  if (model && modelNames) {
    const tried = await slotsFromModel(model);
    if (tried.complete) {
      slots = tried;
      usedModel = true;
    } else {
      modelUnconfirmed = true;
      extraUnmatched = tried.unmatched;
    }
  }
  if (!slots) slots = rules.literal ? emptySlots() : await slotsFromRules(rules);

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
  let { institution, person, venue } = slots;
  const unmatched = [...slots.unmatched];
  for (const u of extraUnmatched) if (!unmatched.some((x) => x.kind === u.kind && x.text === u.text)) unmatched.push(u);

  if (explicit.institution) {
    const ref = await institutionById(explicit.institution);
    if (ref?.id) {
      // The page applied a suggestion: its words leave the topic.
      if (!institution) {
        const offered = (await suggestInstitution(topic)).find((s) => s.id === ref.id);
        if (offered) topic = topic.replace(new RegExp(`\\s*${offered.text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*`, 'i'), ' ').trim();
      }
      institution = { id: ref.id, name: ref.name, text: institution?.id === ref.id ? institution.text : null, from: 'param', ref };
    }
  }
  if (explicit.author) {
    const record = await getResearcher(explicit.author);
    if (record) {
      const role = person?.role ?? (rules.lab || rules.person?.head || model?.intent === 'lab' ? 'head' : 'author');
      // The reader chose among the candidates for a name: that name is settled, and its words leave the topic.
      const chosenFor = unmatched.findIndex((u) => u.kind === 'person');
      if (chosenFor >= 0) {
        unmatched.splice(chosenFor, 1);
        const cut = slots.cut;
        if (!usedModel && (rules.lab || rules.person)) topic = topicOf(q, rules.spans.filter((s) => CONSTRAINT_KINDS.has(s.kind) || s.kind === 'lab' || s.kind === 'person' || cut.includes(s)));
        // The institution the lab's words named was waiting on its head: it applies now.
        const waiting = slots.recognised.findIndex((r) => r.kind === 'institution' && r.id);
        const held = slots.recognised[waiting];
        if (!institution && held?.id) {
          institution = { id: held.id, name: held.value, text: held.text, from: 'query', ref: { id: held.id, name: held.value, country: null } };
          slots.recognised.splice(waiting, 1);
        }
      }
      person = { id: record.id, name: record.name, text: person?.id === record.id ? person.text : null, from: 'param', role, record };
    }
  }
  if (explicit.venue) {
    const v = await venueById(explicit.venue);
    if (v) venue = { ...v, text: venue?.id === v.id ? venue.text : null, from: 'param' };
  }
  if (drop.has('institution') && institution?.from === 'query') institution = null;
  if (drop.has('person') && person?.from === 'query') person = null;
  if (drop.has('venue') && venue?.from === 'query') venue = null;

  const found = [institution, person, venue].some((e) => e?.from === 'query');
  const suggestions = !institution && !usedModel && !rules.literal && !drop.has('institution') ? await suggestInstitution(topic) : [];

  const reading: FindReading = {
    intent: person ? (person.role === 'head' ? 'lab' : 'person') : institution ? 'institution' : 'papers',
    topic,
    people: person ? [{ name: person.text ?? person.name, role: person.role }] : unmatched.filter((u) => u.kind === 'person').map((u) => ({ name: u.text, role: rules.lab || rules.person?.head ? ('head' as const) : ('author' as const) })).slice(0, 2),
    institutions: institution ? [institution.text ?? institution.name] : [...slots.recognised.map((r) => r.text ?? r.value), ...unmatched.filter((u) => u.kind === 'institution').map((u) => u.text)].slice(0, 2),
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
    venue,
    recognised: slots.recognised,
    unmatched,
    suggestions,
    complete: unmatched.length === 0,
    found,
    usedModel,
    modelUnconfirmed,
  };
}
