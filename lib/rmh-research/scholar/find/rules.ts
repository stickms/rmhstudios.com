/**
 * The rule parser of the understood search: what a reader's words say without asking anyone. Pure and client-safe, so
 * the cheap cases never reach a language model and the tests pin them.
 *
 * It finds, by pattern alone:
 *   - years ("since 2020", "2015-2020", "before 2010", "in 2021", "last five years", "past decade");
 *   - an order ("most cited", "newest", "latest");
 *   - open access ("open access", "free to read");
 *   - a document type ("reviews", "preprints", "datasets", "books");
 *   - a field, only when cued ("in neuroscience", "in the field of chemistry");
 *   - a venue, only when cued ("published in Nature", "in the journal Cell");
 *   - a lab ("Doudna lab", "Jennifer Doudna's lab", "johns hopkins kachibatola lab", "lab of Jennifer Doudna",
 *     "sabatini group mit", "zhang lab broad institute"): "lab", "labs", "laboratory", and "group" or "team" where a
 *     name could stand before it or "of <name>" follows. A bare "group" or "team" is a weak cue: "symmetry group" is
 *     not somebody's group, and only the index can tell;
 *   - a person after a title ("Dr. Mahmoud", "Prof Hinton", "PI Smith");
 *   - a person or an institution, only when cued ("by Jennifer Doudna", "at Stanford", "from MIT").
 *
 * Names are never judged here: a cue only says where a name would be. `resolve.server.ts` asks the index whether the
 * words are one, and a weak cue ("by", "at", "from") whose words the index does not know goes back into the topic,
 * because "step by step" and "patients at risk" are not names. A query that uses search syntax (AND, OR, NOT, a
 * field tag, quotes) is `literal`: it is searched exactly as typed.
 */
import { FIELDS } from '../fields';
import { parseQueryTerms } from '../search/query';
import type { WorkSort } from '../types';
import type { FindType } from './types';

export type SpanKind = 'years' | 'sort' | 'oa' | 'type' | 'field' | 'venue' | 'lab' | 'person' | 'institution' | 'noise';

/** A stretch of the query a rule claimed, as offsets into the query. */
export interface Span {
  start: number;
  end: number;
  kind: SpanKind;
}

/** Words that would be a name, and how sure the cue is. A weak cue's words return to the topic when no index knows them. */
export interface Cue {
  text: string;
  strong: boolean;
}

/** One word of the query, without its possessive, and where it stands. */
export interface Word {
  text: string;
  start: number;
  end: number;
}

export interface RuleReading {
  /** Search syntax or quotes: nothing is interpreted. */
  literal: boolean;
  years: { from: number | null; to: number | null };
  sort: WorkSort | null;
  openAccess: boolean;
  type: FindType | null;
  field: number | null;
  venue: Cue | null;
  /**
   * The words before the lab word, in order: an institution, then the head's name, in a split the index has to
   * settle (a name before the institution is another person). `after`: the unclaimed words that follow, where an
   * institution may stand ("zhang lab broad institute"). `weak`: the lab word was a bare "group" or "team".
   */
  lab: { before: string[]; after: Word[]; weak: boolean } | null;
  /**
   * "lab of X", "by X", "Dr. X": a person. `head` when the cue was a lab. `words`, for a lab and a title: the run of
   * words the name begins, which may go on into an institution and a topic ("prof hinton toronto deep learning").
   */
  person: (Cue & { head: boolean; words?: Word[] }) | null;
  institution: Cue | null;
  spans: Span[];
  /** How many words the query has. */
  words: number;
}

interface Token {
  text: string;
  lower: string;
  start: number;
  end: number;
}

const YEAR = '(1[5-9]\\d\\d|20\\d\\d)';
const NUMBER_WORDS: Record<string, number> = {
  one: 1,
  two: 2,
  couple: 2,
  three: 3,
  few: 3,
  four: 4,
  five: 5,
  six: 6,
  seven: 7,
  eight: 8,
  nine: 9,
  ten: 10,
  fifteen: 15,
  twenty: 20,
};
const COUNT = `(\\d{1,2}|${Object.keys(NUMBER_WORDS).join('|')})`;

/** Field names a reader may write after "in": the OpenAlex names, their parts, and the everyday short forms. */
const FIELD_ALIASES: readonly [string, number][] = (() => {
  const out = new Map<string, number>();
  for (const f of FIELDS) {
    const name = f.name.toLowerCase();
    out.set(name, f.id);
    for (const part of name.split(/,| and /)) {
      const p = part.trim();
      // 'energy', 'business', 'arts' and 'management' are everyday words: only the full name counts for those.
      if (p.length > 6 && !['business', 'management', 'engineering'].includes(p)) out.set(p, f.id);
    }
  }
  const extra: Record<string, number> = {
    math: 26,
    maths: 26,
    physics: 31,
    astronomy: 31,
    astrophysics: 31,
    engineering: 22,
    'earth science': 19,
    'earth sciences': 19,
    'materials science': 25,
    agriculture: 11,
    'veterinary science': 34,
    'veterinary medicine': 34,
    economics: 20,
    finance: 20,
    humanities: 12,
    'social science': 33,
  };
  for (const [k, v] of Object.entries(extra)) out.set(k, v);
  // Longest first, so "chemical engineering" wins over "engineering".
  return [...out.entries()].sort((a, b) => b[0].length - a[0].length);
})();

const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const FIELD_RE = new RegExp(
  `\\b(?:in|within)\\s+(?:the\\s+(?:field|area|discipline)s?\\s+of\\s+)?(?:the\\s+)?(${FIELD_ALIASES.map(([a]) => escapeRe(a)).join('|')})\\b`,
  'i',
);

/** Words that end a name: the next cue, or a word no name holds. */
const NAME_STOP = new Set(['at', 'from', 'by', 'in', 'on', 'about', 'for', 'with', 'since', 'after', 'before', 'until', 'published', 'who', 'that', 'and', 'or', 'lab', 'labs', 'laboratory', 'group', 'team']);
/** An institution's name may hold "and", "of", "in", "for" (Texas A and M, Institute for Advanced Study). */
const INSTITUTION_STOP = new Set(['at', 'from', 'by', 'on', 'about', 'with', 'since', 'after', 'before', 'until', 'published', 'who', 'that', 'lab', 'labs']);
/** Words before "lab" that make it a thing and not somebody's group: "wet lab", "national laboratory", "lab on a chip". */
const NOT_A_LAB = new Set([
  'wet', 'dry', 'virtual', 'remote', 'living', 'computer', 'teaching', 'clinical', 'research', 'science', 'bio', 'fab', 'media',
  'innovation', 'national', 'open', 'ai', 'robotics', 'user', 'test', 'testing', 'field', 'hospital', 'the', 'a', 'an', 'in',
  'of', 'for', 'and', 'our', 'my', 'your', 'home', 'school', 'chemistry', 'physics', 'biology', 'language', 'sleep', 'dental',
  'medical', 'diagnostic', 'reference', 'central', 'core', 'animal', 'mobile', 'space', 'design', 'data', 'cloud', 'skills',
  'anatomy', 'simulation', 'cath', 'digital', 'online', 'university', 'college', 'government', 'industrial', 'private',
]);
/**
 * Words before a bare "group" or "team" that make it a thing: "control group", "focus group", "age group", "lie
 * group", "care team". With `NOT_A_LAB`, the words no head of a group is looked up under.
 */
const NOT_A_GROUP = new Set([
  'focus', 'control', 'age', 'working', 'study', 'support', 'ethnic', 'peer', 'treatment', 'placebo', 'intervention',
  'comparison', 'blood', 'social', 'small', 'large', 'minority', 'interest', 'task', 'risk', 'income', 'food', 'functional',
  'lie', 'symmetry', 'point', 'galois', 'abelian', 'finite', 'permutation', 'patient', 'experimental', 'expert', 'advisory',
  'cross', 'inter', 'multi', 'renormalization', 'quantum', 'braid', 'fundamental', 'homotopy', 'mapping', 'class', 'galaxy',
  'local', 'carbonyl', 'hydroxyl', 'methyl', 'amino', 'protecting', 'leaving', 'reading', 'discussion', 'self', 'help', 'mixed',
  'same', 'each', 'between', 'within', 'per', 'this', 'that', 'one', 'two', 'high', 'low', 'big', 'new', 'old', 'sports', 'care',
  'health', 'project', 'surgical', 'nursing', 'multidisciplinary', 'interdisciplinary', 'agile', 'software', 'football',
  'soccer', 'basketball', 'dream', 'red', 'blue', 'trauma', 'response', 'leadership', 'management', 'top', 'work', 'product',
  'stroke', 'emergency', 'rapid', 'cancer', 'tumor', 'tumour', 'cohort', 'case', 'reference', 'vulnerable', 'target', 'parent',
  'student', 'user', 'space', 'ad', 'hoc',
]);
/** Words after "group" or "team" that make it a topic: "group theory", "group therapy", "team science". */
const GROUP_TOPIC = new Set([
  'theory', 'theories', 'theoretic', 'theoretical', 'therapy', 'dynamics', 'work', 'science', 'sport', 'sports', 'based',
  'learning', 'selection', 'decision', 'decisions', 'discussion', 'size', 'velocity', 'delay', 'testing', 'lasso', 'performance',
  'building', 'teaching', 'cohesion', 'identity', 'membership', 'differences', 'comparison', 'analysis', 'interview',
  'interviews', 'study', 'sequential', 'action', 'actions', 'representation', 'representations', 'structure', 'level', 'norms',
  'behavior', 'behaviour', 'processes', 'polarization', 'conflict', 'communication', 'composition', 'effectiveness', 'sparsity',
  'convolution', 'normalization', 'fairness', 'members', 'leader', 'leaders', 'training', 'care', 'meeting', 'meetings',
  'members', 'a', 'b', 'c', 'i', 'ii', 'iii', 'iv', 'v', 'ib', '1', '2', '3',
]);
/** A bare "group" or "team" is only read as a lab in a question this short, its constraints aside. */
const WEAK_LAB_MAX_WORDS = 6;
/** Titles that say the next word is a person's name. "professor" may be the topic ("professor burnout"), so it is weak. */
const TITLES: Record<string, boolean> = { dr: true, prof: true, pi: true, professor: false };
const EDGE_WORDS = new Set(['on', 'about', 'of', 'in', 'for', 'and', 'from', 'at', 'by', 'with', 'that', 'are', 'is', 'regarding', 'concerning', 'the', 'a', 'an', 'to']);

function tokensOf(q: string): Token[] {
  const out: Token[] = [];
  for (const m of q.matchAll(/[\p{L}\p{N}][\p{L}\p{N}'’.&-]*/gu)) {
    const text = m[0].replace(/[.'’-]+$/u, '');
    if (text) out.push({ text, lower: text.toLowerCase(), start: m.index, end: m.index + text.length });
  }
  return out;
}

function countOf(raw: string): number | null {
  const n = /^\d+$/.test(raw) ? Number(raw) : (NUMBER_WORDS[raw.toLowerCase()] ?? null);
  return n != null && n > 0 && n <= 100 ? n : null;
}

/** A name without its possessive: "Doudna's" is "Doudna". */
const bare = (t: string) => t.replace(/['’]s$/iu, '');

/** Whether a token is a title: "Dr", "Prof", "Professor" in any case but "DR" (an abbreviation), and "PI" only in capitals. */
function isTitle(t: Token | undefined): t is Token {
  if (!t || !(t.lower in TITLES)) return false;
  if (t.lower === 'pi') return t.text === 'PI';
  return t.text !== 'DR';
}

/**
 * The words of a question that could hold names: every word outside `spans`, in order. Read by the entity pass
 * (`entities.server.ts`).
 */
export function wordsOutside(q: string, spans: readonly Span[]): Word[] {
  return tokensOf(q)
    .filter((t) => !spans.some((s) => t.start < s.end && t.end > s.start))
    .map((t) => ({ text: bare(t.text), start: t.start, end: t.end }));
}

/**
 * Read the query by rule. `now` gives "last five years" its end. Offsets in `spans` are into `q` exactly as passed.
 */
export function parseRules(q: string, now: Date = new Date()): RuleReading {
  const tokens = tokensOf(q);
  const reading: RuleReading = {
    literal: false,
    years: { from: null, to: null },
    sort: null,
    openAccess: false,
    type: null,
    field: null,
    venue: null,
    lab: null,
    person: null,
    institution: null,
    spans: [],
    words: tokens.length,
  };
  if (parseQueryTerms(q).operators || q.includes('"') || /[()]/.test(q)) return { ...reading, literal: true };

  const year = now.getUTCFullYear();
  const taken = (start: number, end: number) => reading.spans.some((s) => start < s.end && end > s.start);
  const claim = (start: number, end: number, kind: SpanKind) => {
    if (taken(start, end)) return false;
    reading.spans.push({ start, end, kind });
    return true;
  };
  /** Run `re` over the query; `read` takes the first match and says whether to claim it. */
  const rule = (re: RegExp, kind: SpanKind, read: (m: RegExpExecArray) => boolean) => {
    const m = re.exec(q);
    if (!m || taken(m.index, m.index + m[0].length)) return;
    if (read(m)) claim(m.index, m.index + m[0].length, kind);
  };
  const setYears = (from: number | null, to: number | null) => {
    if (reading.years.from != null || reading.years.to != null) return false;
    if (from != null && to != null && from > to) return false;
    reading.years = { from, to };
    return true;
  };

  // ── years ────────────────────────────────────────────────────────────────
  rule(new RegExp(`\\b(?:between|from)\\s+${YEAR}\\s*(?:and|to|-|–|—)\\s*${YEAR}\\b`, 'i'), 'years', (m) => setYears(Number(m[1]), Number(m[2])));
  rule(new RegExp(`\\b${YEAR}\\s*(?:-|–|—|to)\\s*${YEAR}\\b`, 'i'), 'years', (m) => setYears(Number(m[1]), Number(m[2])));
  rule(new RegExp(`\\b(?:since|from|starting(?:\\s+in)?)\\s+${YEAR}\\b(?:\\s+onwards?)?`, 'i'), 'years', (m) => setYears(Number(m[1]), null));
  rule(new RegExp(`\\b${YEAR}\\s+(?:onwards?|and later|or later)\\b`, 'i'), 'years', (m) => setYears(Number(m[1]), null));
  rule(new RegExp(`\\bafter\\s+${YEAR}\\b`, 'i'), 'years', (m) => setYears(Number(m[1]) + 1, null));
  rule(new RegExp(`\\b(?:before|prior to)\\s+${YEAR}\\b`, 'i'), 'years', (m) => setYears(null, Number(m[1]) - 1));
  rule(new RegExp(`\\b(?:until|till|up to|through)\\s+${YEAR}\\b`, 'i'), 'years', (m) => setYears(null, Number(m[1])));
  rule(new RegExp(`\\b(?:published\\s+in|in|during|from the year)\\s+${YEAR}\\b`, 'i'), 'years', (m) => setYears(Number(m[1]), Number(m[1])));
  rule(new RegExp(`\\b(?:(?:in|over|from|during|within)\\s+)?(?:the\\s+)?(?:last|past|previous)\\s+${COUNT}\\s+(years?|decades?)\\b`, 'i'), 'years', (m) => {
    const n = countOf(m[1] ?? '');
    if (n == null) return false;
    return setYears(year - n * (/^decade/i.test(m[2] ?? '') ? 10 : 1), null);
  });
  rule(/\b(?:(?:in|over|from|during|within)\s+)?(?:the\s+)?(?:last|past)\s+(year|decade)\b/i, 'years', (m) => setYears(year - (/^decade/i.test(m[1] ?? '') ? 10 : 1), null));
  rule(/\bthis\s+year\b/i, 'years', () => setYears(year, year));

  // ── order, open access, type ─────────────────────────────────────────────
  rule(/\b(?:(?:sorted\s+|ordered\s+)?by\s+citations?|(?:most|highly|top|highest)[ -]cited|most\s+influential)\b(?:\s+first)?/i, 'sort', () => {
    reading.sort = 'cited';
    return true;
  });
  rule(/\b(?:newest|latest|most\s+recent|recent)\b(?:\s+first)?/i, 'sort', () => {
    if (reading.sort) return false;
    reading.sort = 'newest';
    return true;
  });
  rule(/\b(?:open[ -]access|free\s+to\s+read|freely\s+(?:available|accessible)|free\s+full[ -]text|oa)\b(?:\s+only)?/i, 'oa', () => {
    reading.openAccess = true;
    return true;
  });
  const setType = (type: FindType) => () => {
    if (reading.type) return false;
    reading.type = type;
    return true;
  };
  rule(/\b(?:(?:systematic|literature|scoping)\s+reviews?|review\s+(?:articles?|papers?)|reviews)\b/i, 'type', setType('review'));
  rule(/\bpre-?prints?\b/i, 'type', setType('preprint'));
  rule(/\b(?:datasets|data\s+sets)\b|\b(?:dataset|data\s+set)\s*$/i, 'type', setType('dataset'));
  rule(/\b(?:books|book\s+chapters?|monographs?)\b/i, 'type', setType('book'));
  rule(/\b(?:research\s+software|software\s+(?:packages?|tools?))\b/i, 'type', setType('software'));

  // ── a field and a venue, only when cued ──────────────────────────────────
  rule(FIELD_RE, 'field', (m) => {
    const alias = (m[1] ?? '').toLowerCase();
    const id = FIELD_ALIASES.find(([a]) => a === alias)?.[1] ?? null;
    if (id == null) return false;
    reading.field = id;
    return true;
  });

  const free = (t: Token | undefined): t is Token => !!t && !taken(t.start, t.end);
  /** Up to `max` untaken tokens from `from`, stopping at a stop word. */
  const nameAfter = (from: number, max: number, stop: ReadonlySet<string>): Token[] => {
    const out: Token[] = [];
    for (let i = from; i < tokens.length && out.length < max; i++) {
      const t = tokens[i];
      if (!free(t) || stop.has(t.lower) || /^\d+$/.test(t.lower)) break;
      out.push(t);
    }
    return out;
  };
  const textOf = (list: readonly Token[]) => list.map((t) => bare(t.text)).join(' ');

  const venueCue = /\b(?:published\s+in|appearing\s+in|in\s+the\s+journal|in\s+the\s+proceedings\s+of|journal:|venue:)\s*/i.exec(q);
  if (venueCue && !taken(venueCue.index, venueCue.index + venueCue[0].length)) {
    const at = venueCue.index + venueCue[0].length;
    const first = tokens.findIndex((t) => t.start >= at);
    const name = first < 0 ? [] : nameAfter(first, 6, INSTITUTION_STOP);
    const last = name[name.length - 1];
    if (last && claim(venueCue.index, last.end, 'venue')) reading.venue = { text: textOf(name), strong: true };
  }

  // ── a lab ────────────────────────────────────────────────────────────────
  const wordOf = (t: Token): Word => ({ text: bare(t.text), start: t.start, end: t.end });
  const possessive = (t: Token | undefined) => !!t && /['’]s$/iu.test(t.text);
  let labWeak = false;
  const labAt = tokens.findIndex((t, i) => {
    if (!free(t)) return false;
    if (t.lower === 'lab' || t.lower === 'labs' || t.lower === 'laboratory') return true;
    if (t.lower !== 'group' && t.lower !== 'team') return false;
    const prev = tokens[i - 1];
    const next = tokens[i + 1];
    // "research group" and "Doudna's group" are somebody's.
    if (prev && (prev.lower === 'research' || possessive(prev))) return true;
    if (next && GROUP_TOPIC.has(next.lower)) return false;
    // "group of X", "team led by X": a name follows, if the index knows one.
    if (next && (next.lower === 'of' || (['led', 'run', 'headed'].includes(next.lower) && tokens[i + 2]?.lower === 'by'))) {
      labWeak = true;
      return true;
    }
    // "sabatini group", "stanford bao group": only in a short question, after a word that is not a kind of group.
    // The words a constraint claimed ("reviews", "since 2020") are not counted.
    if (!prev || !free(prev) || tokens.filter((x) => free(x)).length > WEAK_LAB_MAX_WORDS) return false;
    if (NOT_A_LAB.has(prev.lower) || NOT_A_GROUP.has(prev.lower) || NAME_STOP.has(prev.lower) || /\d/.test(prev.lower)) return false;
    labWeak = true;
    return true;
  });
  let labEnd = -1;
  if (labAt >= 0) {
    const labToken = tokens[labAt] as Token;
    const next = tokens[labAt + 1];
    const afterNext = tokens[labAt + 2];
    const ofForm = !!next && (next.lower === 'of' || (['led', 'run', 'headed'].includes(next.lower) && afterNext?.lower === 'by'));
    if (ofForm && next) {
      let from = labAt + (next.lower === 'of' ? 2 : 3);
      // "lab of Dr. Jennifer Doudna": the title is not part of the name.
      if (isTitle(tokens[from])) from++;
      const name = nameAfter(from, 4, NAME_STOP);
      const last = name[name.length - 1];
      // "the lab of", "the research group of": the words before go with it.
      const research = tokens[labAt - 1]?.lower === 'research' && free(tokens[labAt - 1]) ? labAt - 1 : labAt;
      const article = tokens[research - 1];
      const lead = article && article.lower === 'the' && free(article) ? article : (tokens[research] as Token);
      if (last && claim(lead.start, last.end, 'lab')) reading.person = { text: textOf(name), strong: !labWeak, head: true, words: name.map(wordOf) };
    } else {
      let i = labAt - 1;
      // "Doudna research lab": the word between is not part of the name.
      if (tokens[i]?.lower === 'research' && i >= 1) i--;
      const before: Token[] = [];
      let first: Token | undefined;
      for (; i >= 0 && before.length < 6; i--) {
        const t = tokens[i];
        if (!free(t) || NAME_STOP.has(t.lower) || /^\d+$/.test(t.lower)) break;
        // "Dr. Doudna lab": the title ends the name and goes with the span.
        if (isTitle(t) && before.length) {
          first = t;
          break;
        }
        before.unshift(t);
      }
      while (before[0] && before[0].lower === 'the') before.shift();
      const head = before[before.length - 1];
      first ??= before[0];
      if (head && first && !NOT_A_LAB.has(bare(head.lower)) && claim(first.start, labToken.end, 'lab')) {
        reading.lab = { before: before.map((t) => bare(t.text)), after: [], weak: labWeak };
        labEnd = labAt;
      }
    }
  }

  // ── a person after a title ───────────────────────────────────────────────
  if (!reading.lab && !reading.person) {
    const at = tokens.findIndex((t, i) => isTitle(t) && free(t) && free(tokens[i + 1]));
    const title = tokens[at];
    if (title) {
      const name = nameAfter(at + 1, 4, NAME_STOP);
      const last = name[name.length - 1];
      if (last && claim(title.start, last.end, 'person')) {
        reading.person = { text: textOf(name), strong: TITLES[title.lower] === true, head: false, words: name.map(wordOf) };
      }
    }
  }

  // ── a person and an institution, only when cued ──────────────────────────
  if (!reading.lab && !reading.person) {
    const cue = /\b(authored\s+by|written\s+by|author:|by)\s+/i.exec(q);
    if (cue && !taken(cue.index, cue.index + cue[0].length)) {
      const at = cue.index + cue[0].length;
      const first = tokens.findIndex((t) => t.start >= at);
      const name = first < 0 ? [] : nameAfter(first, 4, NAME_STOP);
      const last = name[name.length - 1];
      if (last && claim(cue.index, last.end, 'person')) {
        reading.person = { text: textOf(name), strong: !/^by$/i.test(cue[1] ?? ''), head: false };
      }
    }
  }
  {
    const re = /(?:\b(affiliated\s+with|researchers\s+at|based\s+at|at|from)\s+|(@)\s*)/gi;
    for (let cue = re.exec(q); cue; cue = re.exec(q)) {
      if (taken(cue.index, cue.index + cue[0].length)) continue;
      const at = cue.index + cue[0].length;
      const first = tokens.findIndex((t) => t.start >= at);
      const name = first < 0 ? [] : nameAfter(first, 6, INSTITUTION_STOP);
      const last = name[name.length - 1];
      if (!last) continue;
      if (claim(cue.index, last.end, 'institution')) {
        reading.institution = { text: textOf(name), strong: !/^(?:at|from)$/i.test(cue[1] ?? '') };
        break;
      }
    }
  }

  // ── words that ask and do not describe ───────────────────────────────────
  const lead = /^\s*(?:please\s+)?(?:show\s+me|find\s+me|find|search\s+for|look\s+for|looking\s+for|give\s+me|list|i\s+want|i\s+need|what\s+are|which\s+are)\s+(?:all\s+|any\s+|some\s+|the\s+)?/i.exec(q);
  if (lead && lead[0].trim()) claim(lead.index, lead.index + lead[0].length, 'noise');
  for (const t of tokens) {
    if (['papers', 'publications', 'articles'].includes(t.lower)) claim(t.start, t.end, 'noise');
  }

  // The words after a lab that nothing else claimed: an institution may stand there ("the church lab harvard").
  if (reading.lab && !reading.institution) reading.lab.after = nameAfter(labEnd + 1, 4, INSTITUTION_STOP).map(wordOf);

  reading.spans.sort((a, b) => a.start - b.start);
  return reading;
}

/**
 * The topic: the query with the spans of `kinds` cut out, and the connecting words that cutting left at either end
 * dropped ("reviews on CRISPR since 2020" is "CRISPR"). With nothing cut the query comes back as typed.
 */
export function topicOf(q: string, spans: readonly Span[], kinds?: ReadonlySet<SpanKind>): string {
  const cut = spans.filter((s) => !kinds || kinds.has(s.kind)).sort((a, b) => a.start - b.start);
  if (cut.length === 0) return q.trim();
  let out = '';
  let at = 0;
  for (const s of cut) {
    out += `${q.slice(at, s.start)} `;
    at = Math.max(at, s.end);
  }
  out += q.slice(at);
  const words = out
    .replace(/[,;:]+/g, ' ')
    .split(/\s+/)
    .filter(Boolean);
  while (words.length && EDGE_WORDS.has((words[0] ?? '').toLowerCase())) words.shift();
  while (words.length && EDGE_WORDS.has((words[words.length - 1] ?? '').toLowerCase())) words.pop();
  return words.join(' ');
}

/** The query in the form interpretations are kept under: NFKC, spaces collapsed, lower case. */
export function normalQuery(q: string): string {
  return q.normalize('NFKC').replace(/\s+/g, ' ').trim().toLowerCase();
}

/**
 * The plain ways the words before "lab" can split into an institution and a head, most likely first (the resolver
 * also tries an institution with another person's name before it): the longest
 * institution with a one-word name, then shorter institutions with longer names, then no institution at all, where
 * the words before the name are `rest` and return to the topic. At most three words are a person's name.
 */
export function labSplits(before: readonly string[]): { institution: string | null; person: string; rest: string }[] {
  const out: { institution: string | null; person: string; rest: string }[] = [];
  const n = before.length;
  for (let k = 1; k <= Math.min(3, n - 1); k++) {
    out.push({ institution: before.slice(0, n - k).join(' '), person: before.slice(n - k).join(' '), rest: '' });
  }
  for (let k = Math.min(3, n); k >= 1; k--) out.push({ institution: null, person: before.slice(n - k).join(' '), rest: before.slice(0, n - k).join(' ') });
  return out;
}
