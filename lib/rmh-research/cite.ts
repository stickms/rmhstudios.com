/**
 * References for real papers in five citation styles and three export formats, built from a `CiteRecord`
 * (`cite-record.ts`). Pure and client-safe, so the paper page and the export endpoint run the same code and a copied
 * reference never disagrees with a downloaded one.
 *
 * The styles follow the current editions: APA 7, MLA 9, Chicago author-date 17, Harvard as Cite Them Right gives it,
 * and Vancouver as the NLM's Citing Medicine gives it. Titles are printed as the source gave them and never re-cased,
 * because re-casing breaks gene names, acronyms and proper nouns. When a source leaves a fact out, each style drops
 * that element and closes up around it rather than printing an empty slot.
 */
import type { CiteRecord } from './cite-record';

export type CiteStyle = 'apa' | 'mla' | 'chicago' | 'harvard' | 'vancouver';
export const CITE_STYLES: readonly CiteStyle[] = ['apa', 'mla', 'chicago', 'harvard', 'vancouver'];

export type CiteFormat = 'bibtex' | 'ris' | 'csl-json';
export const CITE_FORMATS: readonly CiteFormat[] = ['bibtex', 'ris', 'csl-json'];

/** A run of reference text. `em` marks what the style sets in italics, such as journal, book and thesis titles. */
export interface CitePart {
  text: string;
  em?: boolean;
}

/**
 * A byline name cut into the pieces the styles need. A name that cannot be cut (one word, an organisation, a name in
 * CJK script written without a space) comes back as `literal`, with `family` holding the same text so keys and
 * sorting still have something to read.
 */
export interface SplitName {
  family: string;
  given: string;
  literal?: string;
  /** Jr., Sr., II, III or IV, kept out of the given name so initials never include it. */
  suffix?: string;
}

// ── names ──────────────────────────────────────────────────────────────────

const PARTICLES = new Set([
  'van',
  'von',
  'de',
  'da',
  'del',
  'della',
  'der',
  'di',
  'du',
  'le',
  'la',
  'ten',
  'ter',
  'dos',
  'das',
  'bin',
  'al',
]);
const SUFFIX = /^(?:jr|sr)\.?$|^(?:ii|iii|iv)$/i;
const CJK = /[぀-ヿ㐀-䶿一-鿿가-힯豈-﫿]/;
/** Words that mark a byline as a body of people, not a person; PubMed lists consortia as authors. */
const ORGANISATION =
  /\b(?:consortium|collaborat\w*|group|organi[sz]ation|committee|society|association|institute|network|initiative|council|agency|investigators|task force|working party)\b/i;
/** Initials as PubMed writes them after a family name: `JA`, `J.A.`, `J-P`. Up to three, as no given name has more. */
const INITIAL_RUN = /^\p{Lu}\.?(?:-?\p{Lu}\.?){0,2}$/u;

function normaliseSuffix(s: string): string {
  const bare = s.replace(/\.$/, '').toLowerCase();
  return bare === 'jr' || bare === 'sr' ? `${bare[0]!.toUpperCase()}${bare[1]}.` : bare.toUpperCase();
}

/** `JA` to `J. A.`, so a PubMed byline reads like every other source's. */
function expandInitials(run: string): string {
  return run
    .replace(/\./g, '')
    .split('-')
    .map((seg) => Array.from(seg, (c) => `${c}.`).join(' '))
    .join('-');
}

const hasLower = (s: string) => /\p{Ll}/u.test(s);

function withSuffix(name: SplitName, suffix: string | undefined): SplitName {
  return suffix ? { ...name, suffix: normaliseSuffix(suffix) } : name;
}

function asLiteral(text: string): SplitName {
  return { family: text, given: '', literal: text };
}

/** `Family, Given`, `Family, Given, Jr.`, BibTeX's `Family, Jr., Given`, and `Given Family, Jr.`. */
function fromInverted(text: string): SplitName {
  const parts = text
    .split(',')
    .map((p) => p.trim())
    .filter(Boolean);
  const family = parts[0];
  if (!family || parts.length < 2) return asLiteral(text);
  const tail = parts.slice(1);
  const suffix = tail.find((p) => SUFFIX.test(p));
  const givenParts = tail.filter((p) => !SUFFIX.test(p));
  if (!givenParts.length) {
    // Nothing but a suffix after the comma: the name before it is in natural order.
    const inner = splitName(family);
    return inner.literal === undefined ? withSuffix(inner, suffix) : asLiteral(text);
  }
  const words = givenParts.join(' ').split(' ');
  let trailing: string | undefined;
  if (!suffix && words.length > 1 && SUFFIX.test(words[words.length - 1]!)) trailing = words.pop();
  let given = words.join(' ');
  if (INITIAL_RUN.test(given) && hasLower(family)) given = expandInitials(given);
  return withSuffix({ family, given }, suffix ?? trailing);
}

/** Cuts a byline name into family name, given name and suffix (see `SplitName`). */
export function splitName(name: string): SplitName {
  const text = name.replace(/\s+/g, ' ').trim();
  if (!text) return { family: '', given: '' };
  if (CJK.test(text)) {
    if (!text.includes(' ')) return asLiteral(text);
    // Chinese, Japanese and Korean names in their own script put the family name first.
    const [family = '', ...rest] = text.split(' ');
    return { family, given: rest.join(' ') };
  }
  if (/\d/.test(text) || ORGANISATION.test(text)) return asLiteral(text);
  if (text.includes(',')) return fromInverted(text);

  const words = text.split(' ');
  let suffix: string | undefined;
  const last = words[words.length - 1]!;
  // Jr. and Sr. are never initials, but a lone II or IV after one word may be PubMed's initials (`Smith IV`).
  if (words.length > 1 && SUFFIX.test(last) && (/^[js]r/i.test(last) || words.length > 2)) suffix = words.pop();
  if (words.length < 2) return asLiteral(text);

  const end = words[words.length - 1]!;
  const before = words.slice(0, -1).join(' ');
  if (INITIAL_RUN.test(end) && hasLower(before)) {
    // PubMed's order: `Doudna JA`, the family name first and the initials without stops.
    return withSuffix({ family: before, given: expandInitials(end) }, suffix);
  }
  let start = words.length - 1;
  // Particles join the family name. The first word always stays a given name, so `Al Gore` and `Bin Zhang` hold.
  while (start > 1 && PARTICLES.has(words[start - 1]!.toLowerCase())) start--;
  return withSuffix({ family: words.slice(start).join(' '), given: words.slice(0, start).join(' ') }, suffix);
}

/** Each given name as a group of initials: `Jean-Paul Anne` gives `[['J', 'P'], ['A']]`. */
function initialGroups(given: string): string[][] {
  const groups: string[][] = [];
  for (const word of given.split(/\s+/)) {
    if (!word) continue;
    if (INITIAL_RUN.test(word) && !word.includes('-')) {
      for (const c of word.replace(/\./g, '')) groups.push([c]);
      continue;
    }
    const group = word
      .split('-')
      .map((seg) => Array.from(seg.replace(/[^\p{L}]/gu, ''))[0])
      .filter((c): c is string => !!c)
      .map((c) => c.toUpperCase());
    if (group.length) groups.push(group);
  }
  return groups;
}

/** `Jennifer Anne` to `J. A.`; `Jean-Paul` to `J.-P.`. */
export function initials(given: string): string {
  return initialGroups(given)
    .map((g) => g.map((c) => `${c}.`).join('-'))
    .join(' ');
}

const suffixAfterComma = (n: SplitName) => (n.suffix ? `, ${n.suffix}` : '');

function inverted(n: SplitName): string {
  if (n.literal !== undefined) return n.literal;
  return n.given ? `${n.family}, ${n.given}${suffixAfterComma(n)}` : n.family;
}

function natural(n: SplitName): string {
  if (n.literal !== undefined) return n.literal;
  return n.given ? `${n.given} ${n.family}${suffixAfterComma(n)}` : n.family;
}

function apaName(n: SplitName): string {
  if (n.literal !== undefined) return n.literal;
  return n.given ? `${n.family}, ${initials(n.given)}${suffixAfterComma(n)}` : n.family;
}

/** Cite Them Right closes the initials up: `J.A.`. */
function harvardName(n: SplitName): string {
  if (n.literal !== undefined) return n.literal;
  const given = initialGroups(n.given)
    .map((g) => g.map((c) => `${c}.`).join('-'))
    .join('');
  return given ? `${n.family}, ${given}${suffixAfterComma(n)}` : n.family;
}

/** NLM writes initials with no stops, spaces or hyphens, and the suffix bare: `King ML Jr`. */
function vancouverName(n: SplitName): string {
  if (n.literal !== undefined) return n.literal;
  const given = initialGroups(n.given).flat().join('');
  const suffix = n.suffix ? ` ${n.suffix.replace(/\.$/, '')}` : '';
  return given ? `${n.family} ${given}${suffix}` : `${n.family}${suffix}`;
}

// ── the facts every style reads ──────────────────────────────────────────

type Kind = 'article' | 'preprint' | 'book' | 'chapter' | 'paper' | 'thesis' | 'other';

/** OpenAlex and Crossref work types, plus PubMed publication types in lower case (`pubmed.server.ts`). */
const KINDS: Record<string, Kind> = {
  article: 'article',
  review: 'article',
  letter: 'article',
  editorial: 'article',
  'journal-article': 'article',
  'journal article': 'article',
  preprint: 'preprint',
  'posted-content': 'preprint',
  book: 'book',
  monograph: 'book',
  'edited-book': 'book',
  'reference-book': 'book',
  'book-chapter': 'chapter',
  'book-section': 'chapter',
  'book-part': 'chapter',
  'proceedings-article': 'paper',
  dissertation: 'thesis',
};

/**
 * OpenAlex and Crossref types that are not papers in their venue even when they name one: a dataset deposited on
 * Zenodo is not an article in Zenodo. These stay generic items.
 */
const NOT_PAPERS = new Set([
  'dataset',
  'database',
  'component',
  'supplementary-materials',
  'paratext',
  'libguides',
  'reference-entry',
  'report',
  'report-component',
  'report-series',
  'standard',
  'grant',
  'peer-review',
  'journal',
  'journal-issue',
  'journal-volume',
  'proceedings',
  'proceedings-series',
  'book-series',
  'book-set',
  'other',
]);

function kindOf(type: string | undefined, venue: string | null): Kind {
  if (type && Object.hasOwn(KINDS, type)) return KINDS[type]!;
  if (type && NOT_PAPERS.has(type)) return 'other';
  // A record with a venue and no type, or a type not listed above, is read as a journal article, the commonest case by
  // far. PubMed has dozens of publication types (`case reports`, `meta-analysis`, `randomized controlled trial`), nearly
  // all of them for journal items, and records saved before `pubmed.server.ts` preferred `journal article` carry them.
  return venue ? 'article' : 'other';
}

interface Facts {
  names: SplitName[];
  more: boolean;
  title: string;
  kind: Kind;
  year: number | null;
  /** Year, month and day, as far as the source's date goes. */
  dateParts: number[] | null;
  venue: string | null;
  volume: string | null;
  issue: string | null;
  firstPage: string | null;
  lastPage: string | null;
  publisher: string | null;
  doi: string | null;
  /** Where the reference points a reader: the DOI link when there is one, else the record's own link. */
  link: string | null;
  pmid: string | null;
  pmcid: string | null;
  arxiv: string | null;
}

const tidy = (s: string | null | undefined): string | null => s?.replace(/\s+/g, ' ').trim() || null;

/** Inline markup OpenAlex and Crossref leave in some titles (`<i>E. coli</i>`), which no style prints. */
const TITLE_MARKUP = /<\/?(?:i|b|em|strong|sup|sub|scp|sc|span|u|mml:[a-z]+|math)\b[^>]*>/gi;

function facts(rec: CiteRecord): Facts {
  const type = rec.type?.trim().toLowerCase();
  const venue = tidy(rec.venue);
  const kind = kindOf(type, venue);

  let firstPage = tidy(rec.biblio.firstPage);
  let lastPage = tidy(rec.biblio.lastPage);
  if (firstPage && !lastPage) {
    // Some sources put the whole range in the first-page field.
    const range = /^(\S+?)\s*[-‐‑–—]+\s*(\S+)$/.exec(firstPage);
    if (range?.[1] && range[2]) {
      firstPage = range[1];
      lastPage = range[2];
    }
  }
  if (lastPage === firstPage) lastPage = null;

  const dm = rec.date ? /^(\d{4})(?:-(\d{1,2})(?:-(\d{1,2}))?)?/.exec(rec.date) : null;
  const dateParts = dm ? dm.slice(1).filter((p): p is string => !!p).map(Number) : null;
  const year = rec.year ?? dateParts?.[0] ?? null;

  const doi = tidy(rec.ids.doi)?.replace(/^(?:https?:\/\/(?:dx\.)?doi\.org\/|doi:\s*)/i, '') || null;
  return {
    names: rec.authors.map(splitName).filter((n) => n.family || n.given),
    more: rec.moreAuthors,
    title: tidy(rec.title.replace(TITLE_MARKUP, '')) ?? '',
    kind,
    year,
    dateParts: dateParts && dateParts[0] === year ? dateParts : year ? [year] : null,
    venue,
    volume: tidy(rec.biblio.volume),
    issue: tidy(rec.biblio.issue),
    firstPage,
    lastPage,
    publisher: tidy(rec.publisher),
    doi,
    link: doi ? `https://doi.org/${doi}` : tidy(rec.url),
    pmid: tidy(rec.ids.pmid),
    pmcid: tidy(rec.ids.pmcid),
    arxiv: tidy(rec.ids.arxiv)?.replace(/^arxiv:/i, '') ?? null,
  };
}

function pages(f: Facts, dash: string): string | null {
  if (!f.firstPage) return null;
  return f.lastPage ? `${f.firstPage}${dash}${f.lastPage}` : f.firstPage;
}

/** NLM drops the leading digits the last page shares with the first: 1258-65, 123-9. */
function nlmPages(f: Facts): string | null {
  const first = f.firstPage;
  const last = f.lastPage;
  if (!first || !last) return first;
  if (/^\d+$/.test(first) && /^\d+$/.test(last) && first.length === last.length && Number(last) > Number(first)) {
    let i = 0;
    while (first[i] === last[i]) i++;
    return `${first}-${last.slice(i)}`;
  }
  return `${first}-${last}`;
}

const isBookish = (f: Facts) => f.kind === 'book' || f.kind === 'thesis';
const isInBook = (f: Facts) => (f.kind === 'chapter' || f.kind === 'paper') && !!f.venue;
const endsSentence = (s: string) => /[.?!]$/.test(s);

// Theses. OpenAlex and Crossref call doctoral and master's theses alike `dissertation`, so a record cannot say which
// degree it was for. Every style uses its doctoral label, as BibTeX's `@phdthesis` does: APA's `Doctoral dissertation`,
// MLA's `PhD dissertation`, Chicago's `PhD diss.`, Harvard's `PhD thesis` and NLM's `[dissertation]`.

/**
 * A book's publisher, or the institution that awarded a thesis. For a thesis in a repository the source's host
 * institution is the publisher and the repository is the venue, so the publisher comes first and the venue stands in
 * when there is no publisher.
 */
const publisherOf = (f: Facts) => f.publisher ?? (f.kind === 'thesis' ? f.venue : null);

/** The repository or database holding a thesis, when the record names one apart from the institution: `DSpace@MIT`. */
function thesisArchive(f: Facts): string | null {
  if (f.kind !== 'thesis' || !f.publisher || !f.venue) return null;
  return f.venue.toLowerCase() === f.publisher.toLowerCase() ? null : f.venue;
}

// ── the five styles ──────────────────────────────────────────────────────

/** Collects the parts of a reference, merging neighbours that share a face. */
class Writer {
  readonly parts: CitePart[] = [];

  add(text: string, em = false): this {
    if (!text) return this;
    const prev = this.parts[this.parts.length - 1];
    if (prev && !!prev.em === em) prev.text += text;
    else this.parts.push(em ? { text, em: true } : { text });
    return this;
  }

  /** A space, unless this is the start of the reference. */
  space(): this {
    return this.parts.length ? this.add(' ') : this;
  }

  /** Closes the sentence so far with a full stop, unless it already ends in one. */
  stop(): this {
    const prev = this.parts[this.parts.length - 1];
    return prev && !endsSentence(prev.text) ? this.add('.') : this;
  }
}

function apaAuthors(f: Facts): string {
  const names = f.names.map(apaName);
  const n = names.length;
  // The byline was cut, so the real last author is unknown: list what is known and say there are more.
  if (f.more) return `${names.slice(0, 19).join(', ')}, et al.`;
  if (n === 1) return names[0]!;
  if (n <= 20) return `${names.slice(0, -1).join(', ')}, & ${names[n - 1]}`;
  return `${names.slice(0, 19).join(', ')}, . . . ${names[n - 1]}`;
}

function apa(f: Facts, w: Writer): void {
  const date = `(${f.year ?? 'n.d.'}).`;
  // APA italicises the title of a work that stands alone: a book, a thesis, and an informally published work such as
  // a preprint. The description in square brackets after it is in roman.
  const title = () => {
    w.add(f.title, isBookish(f) || f.kind === 'preprint');
    if (f.kind === 'preprint') w.add(' [Preprint]');
    if (f.kind === 'thesis') {
      const school = publisherOf(f);
      w.add(school ? ` [Doctoral dissertation, ${school}]` : ' [Doctoral dissertation]');
    }
    w.stop();
  };
  // With no author, APA moves the title into the author's place, ahead of the date.
  if (f.names.length) {
    w.add(apaAuthors(f)).stop().add(` ${date}`);
    if (f.title) {
      w.space();
      title();
    }
  } else if (f.title) {
    title();
    w.add(` ${date}`);
  } else w.add(date);

  const range = pages(f, '–');
  if (f.kind === 'thesis') {
    // The institution is in the description; the source element names the archive that holds the thesis.
    const archive = thesisArchive(f);
    if (archive) w.add(` ${archive}`).stop();
  } else if (f.kind === 'book') {
    if (f.publisher) w.add(` ${f.publisher}`).stop();
  } else if (f.kind === 'preprint') {
    if (f.venue) w.add(` ${f.venue}`).stop();
  } else if (isInBook(f)) {
    w.add(' In ').add(f.venue!, true);
    if (range) w.add(` (pp. ${range})`);
    w.stop();
    if (f.publisher) w.add(` ${f.publisher}`).stop();
  } else if (f.venue) {
    w.add(' ').add(f.venue, true);
    if (f.volume) {
      w.add(', ').add(f.volume, true);
      if (f.issue) w.add(`(${f.issue})`);
    }
    if (range) w.add(`, ${range}`);
    w.stop();
  }
  if (f.link) w.add(` ${f.link}`);
}

function mlaAuthors(f: Facts): string {
  const [first, second] = f.names;
  if (!first) return '';
  if (f.names.length >= 3 || f.more) return `${inverted(first)}, et al.`;
  return second ? `${inverted(first)}, and ${natural(second)}` : inverted(first);
}

/**
 * After an unpublished thesis's title MLA gives the year, then the institution and the kind of work. A repository that
 * holds the thesis is a second container, followed by the link.
 */
function mlaThesis(f: Facts, w: Writer): void {
  if (f.year) w.space().add(String(f.year)).stop();
  const school = publisherOf(f);
  w.space().add(school ? `${school}, PhD dissertation` : 'PhD dissertation').stop();
  const archive = thesisArchive(f);
  if (archive) w.add(' ').add(archive, true);
  if (f.link) w.add(archive ? `, ${f.link}` : ` ${f.link}`);
  if (archive || f.link) w.stop();
}

function mla(f: Facts, w: Writer): void {
  if (f.names.length) w.add(mlaAuthors(f)).stop();
  if (f.title) {
    w.space();
    if (isBookish(f)) w.add(f.title, true).stop();
    else w.add(`“${f.title}${endsSentence(f.title) ? '' : '.'}”`);
  }
  if (f.kind === 'thesis') {
    mlaThesis(f, w);
    return;
  }
  // MLA's container, in its order (container, number, publisher, date, location), separated by commas and closed by
  // one full stop. Journals are not given a publisher.
  const range = pages(f, '–');
  const publisher = f.kind === 'book' || isInBook(f) ? f.publisher : null;
  const items: CitePart[] = [];
  if (!isBookish(f) && f.venue) items.push({ text: f.venue, em: true });
  if (f.volume) items.push({ text: `vol. ${f.volume}` });
  if (f.issue) items.push({ text: `no. ${f.issue}` });
  if (publisher) items.push({ text: publisher });
  if (f.year) items.push({ text: String(f.year) });
  if (range) items.push({ text: `${f.lastPage ? 'pp.' : 'p.'} ${range}` });
  if (f.link) items.push({ text: f.link });
  items.forEach((item, i) => {
    if (i) w.add(', ');
    else w.space();
    w.add(item.text, !!item.em);
  });
  if (items.length) w.stop();
}

function chicagoAuthors(f: Facts): string {
  const names = f.names.map((n, i) => (i === 0 ? inverted(n) : natural(n)));
  const n = names.length;
  if (f.more || n > 10) return `${names.slice(0, 7).join(', ')}, et al.`;
  if (n === 1) return names[0]!;
  return `${names.slice(0, -1).join(', ')}, and ${names[n - 1]}`;
}

function chicago(f: Facts, w: Writer): void {
  const year = f.year ? `${f.year}.` : 'n.d.';
  // Chicago sets a book's title in italics, and a thesis's, like an article's, in quotation marks.
  const title = () => {
    if (f.kind === 'book') w.add(f.title, true).stop();
    else w.add(`“${f.title}${endsSentence(f.title) ? '' : '.'}”`);
  };
  if (f.names.length) {
    w.add(chicagoAuthors(f)).stop().add(` ${year}`);
    if (f.title) {
      w.space();
      title();
    }
  } else if (f.title) {
    title();
    w.add(` ${year}`);
  } else w.add(year);

  const range = pages(f, '–');
  if (f.kind === 'thesis') {
    const school = publisherOf(f);
    w.add(school ? ` PhD diss., ${school}` : ' PhD diss.').stop();
  } else if (f.kind === 'book') {
    if (f.publisher) w.add(` ${f.publisher}`).stop();
  } else if (f.kind === 'preprint') {
    w.add(' Preprint');
    if (f.venue) w.add(`, ${f.venue}`);
    w.stop();
  } else if (isInBook(f)) {
    w.add(' In ').add(f.venue!, true);
    if (range) w.add(`, ${range}`);
    w.stop();
    if (f.publisher) w.add(` ${f.publisher}`).stop();
  } else if (f.venue) {
    w.add(' ').add(f.venue, true);
    if (f.volume) w.add(` ${f.volume}`);
    if (f.issue) w.add(f.volume ? ` (${f.issue})` : `, no. ${f.issue}`);
    if (range) w.add(f.volume || f.issue ? `: ${range}` : `, ${range}`);
    w.stop();
  }
  if (f.link) w.add(` ${f.link}`).stop();
}

function harvardAuthors(f: Facts): string {
  const names = f.names.map(harvardName);
  const n = names.length;
  if (f.more || n >= 4) return `${names[0]} et al.`;
  if (n === 1) return names[0]!;
  return `${names.slice(0, -1).join(', ')} and ${names[n - 1]}`;
}

function harvard(f: Facts, w: Writer): void {
  const year = `(${f.year ?? 'no date'})`;
  const title = () => (isBookish(f) ? w.add(f.title, true) : w.add(`‘${f.title}’`));
  if (f.names.length) {
    w.add(harvardAuthors(f)).add(` ${year}`);
    if (f.title) {
      w.space();
      title();
    }
  } else if (f.title) {
    title();
    w.add(` ${year}`);
  } else w.add(year);
  // After `Author (Year) ‘Title’` the container follows a comma; after `‘Title’ (Year)` it follows a space.
  const lead = f.names.length && f.title ? ', ' : ' ';

  const range = pages(f, '–');
  const pp = range ? `${f.lastPage ? 'pp.' : 'p.'} ${range}` : null;
  if (isBookish(f)) {
    w.stop();
    // Cite Them Right puts the degree statement between the title and the awarding institution.
    if (f.kind === 'thesis') w.add(' PhD thesis.');
    const publisher = publisherOf(f);
    if (publisher) w.add(` ${publisher}`).stop();
  } else if (f.kind === 'preprint') {
    if (f.venue) w.add(`${lead}${f.venue}`);
    w.add(' [Preprint].');
  } else if (isInBook(f)) {
    w.add(`${lead}in `).add(f.venue!, true).stop();
    const tail = [f.publisher, pp].filter(Boolean).join(', ');
    if (tail) w.add(` ${tail}`).stop();
  } else if (f.venue) {
    w.add(lead).add(f.venue, true);
    if (f.volume) w.add(`, ${f.volume}${f.issue ? `(${f.issue})` : ''}`);
    if (pp) w.add(`, ${pp}`);
    w.stop();
  } else w.stop();
  if (f.link) w.add(` Available at: ${f.link}`).stop();
}

function vancouverAuthors(f: Facts): string {
  const names = f.names.map(vancouverName);
  if (f.more || names.length > 6) return `${names.slice(0, 6).join(', ')}, et al.`;
  return names.join(', ');
}

function vancouver(f: Facts, w: Writer): void {
  if (f.names.length) w.add(vancouverAuthors(f)).stop();
  if (f.title) {
    w.space().add(f.title);
    if (f.kind === 'preprint') w.add(' [Preprint]');
    if (f.kind === 'thesis') w.add(' [dissertation]');
    w.stop();
  }
  // Citing Medicine prints `[date unknown]` where a date belongs and the source has none.
  const date = f.year ? String(f.year) : '[date unknown]';
  const publication = (who: string | null) => {
    if (who) w.space().add(`${who}; ${date}`).stop();
    else if (f.year) w.space().add(date).stop();
  };
  const range = nlmPages(f);
  // Citing Medicine puts a thesis's place of publication before the institution, but no source gives one, so it is
  // left out rather than guessed.
  if (isBookish(f)) publication(publisherOf(f));
  else if (f.kind === 'preprint') publication(f.venue);
  else if (isInBook(f)) {
    w.space().add(`In: ${f.venue}`).stop();
    publication(f.publisher);
    if (range) w.add(` p. ${range}.`);
  } else if (f.venue) {
    w.space().add(f.venue).stop().add(` ${date}`);
    if (f.volume) w.add(`;${f.volume}`);
    if (f.issue) w.add(f.volume ? `(${f.issue})` : `;(${f.issue})`);
    if (range) w.add(`:${range}`);
    w.stop();
  } else if (f.year) w.space().add(date).stop();
  if (f.doi) w.add(` doi:${f.doi}`).stop();
  else if (f.link) w.space().add(`Available from: ${f.link}`);
  if (f.pmid) w.space().add(`PMID: ${f.pmid}.`);
}

const STYLES: Record<CiteStyle, (f: Facts, w: Writer) => void> = { apa, mla, chicago, harvard, vancouver };

/** The reference in one style, as runs of plain and italic text. */
export function citationParts(rec: CiteRecord, style: CiteStyle): CitePart[] {
  const w = new Writer();
  STYLES[style](facts(rec), w);
  return w.parts;
}

/** The reference in one style as plain text, for the clipboard. */
export function formatCitation(rec: CiteRecord, style: CiteStyle): string {
  return citationParts(rec, style)
    .map((p) => p.text)
    .join('');
}

// ── BibTeX ───────────────────────────────────────────────────────────────

const LATEX: Record<string, string> = {
  '\\': '\\textbackslash{}',
  '{': '\\{',
  '}': '\\}',
  '&': '\\&',
  '%': '\\%',
  $: '\\$',
  '#': '\\#',
  _: '\\_',
  '^': '\\textasciicircum{}',
  '~': '\\textasciitilde{}',
};

/** One pass, so the braces a replacement adds are never escaped again. */
const latex = (s: string) => s.replace(/[\\{}&%$#_^~]/g, (c) => LATEX[c] ?? c);

/**
 * biblatex reads `url` and `doi` verbatim and `\url` reads its argument raw, so these keep their characters as
 * written. Only braces and backslashes are percent-encoded, since they would unbalance the entry.
 */
const verbatim = (s: string) => s.replace(/[{}\\]/g, (c) => encodeURIComponent(c));

const BIB_TYPE: Record<Kind, string> = {
  article: 'article',
  preprint: 'misc',
  book: 'book',
  chapter: 'incollection',
  paper: 'inproceedings',
  thesis: 'phdthesis',
  other: 'misc',
};

const KEY_STOPWORDS = new Set(['a', 'an', 'the', 'on', 'of']);
const FOLD: Record<string, string> = { ß: 'ss', æ: 'ae', œ: 'oe', ø: 'o', ł: 'l', đ: 'd', ð: 'd', þ: 'th', ı: 'i' };

/** Lower-case ASCII letters and digits only, with accents dropped: `Núñez` gives `nunez`. */
function fold(s: string): string {
  return s
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[ßæœøłđðþı]/g, (c) => FOLD[c] ?? '')
    .replace(/[^a-z0-9]/g, '');
}

/** Google Scholar's key shape: first author's family name, year, first word of the title that says something. */
function baseKey(f: Facts): string {
  const first = f.names[0];
  // An organisation's full name makes an unwieldy key; its first word is enough to find it.
  const author = first ? fold(first.literal !== undefined ? (first.literal.split(' ')[0] ?? '') : first.family) : '';
  const word = f.title
    .split(/[\s\-‐–—:;,./()[\]'"“”‘’?!]+/)
    .map(fold)
    .find((t) => t && !KEY_STOPWORDS.has(t));
  return `${author}${f.year ?? ''}${word ?? ''}` || 'ref';
}

/** a, b, … z, aa, ab: the suffix for the nth repeat of a key. */
function keySuffix(n: number): string {
  let out = '';
  let i = n;
  do {
    out = String.fromCharCode(97 + (i % 26)) + out;
    i = Math.floor(i / 26) - 1;
  } while (i >= 0);
  return out;
}

function bibName(n: SplitName): string {
  if (n.literal !== undefined || !n.given) return `{${latex(n.literal ?? n.family)}}`;
  // BibTeX's three-part form puts the suffix between the family and given names.
  return n.suffix
    ? `${latex(n.family)}, ${latex(n.suffix)}, ${latex(n.given)}`
    : `${latex(n.family)}, ${latex(n.given)}`;
}

function bibEntry(f: Facts, rec: CiteRecord, key: string): string {
  const type = BIB_TYPE[f.kind];
  const fields: [string, string][] = [];
  const put = (name: string, value: string | null) => {
    if (value) fields.push([name, value]);
  };
  if (f.names.length) put('author', [...f.names.map(bibName), ...(f.more ? ['others'] : [])].join(' and '));
  if (f.title) put('title', `{${latex(f.title)}}`);
  const venue = f.venue ? latex(f.venue) : null;
  const school = publisherOf(f);
  if (type === 'article') put('journal', venue);
  else if (type === 'incollection' || type === 'inproceedings') put('booktitle', venue);
  else if (type === 'phdthesis') put('school', school && latex(school));
  else if (type === 'misc') put('howpublished', venue);
  put('year', f.year ? String(f.year) : null);
  put('volume', f.volume && latex(f.volume));
  put('number', f.issue && latex(f.issue));
  const range = pages(f, '--');
  put('pages', range && latex(range));
  if (type !== 'article' && type !== 'phdthesis') put('publisher', f.publisher && latex(f.publisher));
  if (f.kind === 'preprint' && f.arxiv) {
    put('eprint', verbatim(f.arxiv));
    put('archivePrefix', 'arXiv');
  }
  put('doi', f.doi && verbatim(f.doi));
  // The record's link is the DOI link when there is a DOI, which the doi field already carries.
  const url = tidy(rec.url);
  if (url && !(f.doi && url.toLowerCase() === `https://doi.org/${f.doi}`.toLowerCase())) put('url', verbatim(url));
  put('note', f.pmid && `PMID: ${latex(f.pmid)}`);
  return `@${type}{${key},\n${fields.map(([k, v]) => `  ${k} = {${v}}`).join(',\n')}\n}`;
}

/** A BibTeX file: one entry per record, keys made unique within the file, a blank line between entries. */
export function toBibtex(recs: readonly CiteRecord[]): string {
  const used = new Set<string>();
  const entries = recs.map((rec) => {
    const f = facts(rec);
    const base = baseKey(f);
    let key = base;
    for (let i = 0; used.has(key); i++) key = `${base}${keySuffix(i)}`;
    used.add(key);
    return bibEntry(f, rec, key);
  });
  return entries.length ? `${entries.join('\n\n')}\n` : '';
}

// ── RIS ──────────────────────────────────────────────────────────────────

const RIS_TYPE: Record<Kind, string> = {
  article: 'JOUR',
  preprint: 'UNPB',
  book: 'BOOK',
  chapter: 'CHAP',
  paper: 'CPAPER',
  thesis: 'THES',
  other: 'GEN',
};

function risRecord(rec: CiteRecord): string {
  const f = facts(rec);
  const lines: string[] = [];
  // RIS is one value per line, so a value never carries a line break.
  const put = (tag: string, value: string | null | undefined) => {
    const v = tidy(value);
    if (v) lines.push(`${tag}  - ${v}`);
  };
  put('TY', RIS_TYPE[f.kind]);
  for (const n of f.names) put('AU', inverted(n));
  put('TI', f.title);
  put('T2', f.venue);
  put('PY', f.year ? String(f.year) : null);
  const [y, m, d] = f.dateParts ?? [];
  if (y && m) put('DA', [y, m, d].filter(Boolean).map((p, i) => String(p).padStart(i ? 2 : 4, '0')).join('/'));
  put('VL', f.volume);
  put('IS', f.issue);
  put('SP', f.firstPage);
  put('EP', f.lastPage);
  put('PB', f.publisher);
  put('DO', f.doi);
  put('UR', tidy(rec.url) ?? f.link);
  put('AN', f.pmid);
  put('ID', rec.id);
  lines.push('ER  - ');
  return lines.join('\r\n');
}

/** An RIS file: CRLF line endings as the format asks, each record closed by `ER`, a blank line between records. */
export function toRis(recs: readonly CiteRecord[]): string {
  return recs.map((rec) => `${risRecord(rec)}\r\n`).join('\r\n');
}

// ── CSL-JSON ─────────────────────────────────────────────────────────────

const CSL_TYPE: Record<Kind, string> = {
  article: 'article-journal',
  preprint: 'article',
  book: 'book',
  chapter: 'chapter',
  paper: 'paper-conference',
  thesis: 'thesis',
  other: 'document',
};

type CslName = { family: string; given: string; suffix?: string } | { literal: string };

function cslName(n: SplitName): CslName {
  if (n.literal !== undefined || !n.given) return { literal: n.literal ?? n.family };
  return n.suffix ? { family: n.family, given: n.given, suffix: n.suffix } : { family: n.family, given: n.given };
}

function cslItem(rec: CiteRecord): Record<string, unknown> {
  const f = facts(rec);
  const item: Record<string, unknown> = { id: rec.id, type: CSL_TYPE[f.kind] };
  const put = (name: string, value: unknown) => {
    if (value !== null && value !== undefined && value !== '') item[name] = value;
  };
  put('title', f.title);
  if (f.names.length) item.author = f.names.map(cslName);
  if (f.dateParts) item.issued = { 'date-parts': [f.dateParts] };
  if (f.kind === 'thesis') {
    // CSL files a thesis under its institution (`publisher`) and the repository that holds it (`archive`).
    put('publisher', publisherOf(f));
    put('archive', thesisArchive(f));
  } else {
    put('container-title', f.venue);
    put('volume', f.volume);
    put('issue', f.issue);
    put('page', pages(f, '-'));
    put('publisher', f.publisher);
  }
  put('DOI', f.doi);
  put('URL', tidy(rec.url) ?? f.link);
  put('PMID', f.pmid);
  put('PMCID', f.pmcid);
  return item;
}

/** A CSL-JSON array, the input every citeproc processor and reference manager reads. */
export function toCslJson(recs: readonly CiteRecord[]): string {
  return `${JSON.stringify(recs.map(cslItem), null, 2)}\n`;
}

// ── export ───────────────────────────────────────────────────────────────

const EXPORTERS: Record<CiteFormat, { run: (recs: readonly CiteRecord[]) => string; mime: string; ext: string }> = {
  bibtex: { run: toBibtex, mime: 'application/x-bibtex', ext: 'bib' },
  ris: { run: toRis, mime: 'application/x-research-info-systems', ext: 'ris' },
  'csl-json': { run: toCslJson, mime: 'application/vnd.citationstyles.csl+json', ext: 'json' },
};

/** A file of the records in one format, with its media type and file extension (without the dot). */
export function exportCitations(
  recs: readonly CiteRecord[],
  format: CiteFormat,
): { text: string; mime: string; ext: string } {
  const { run, mime, ext } = EXPORTERS[format];
  return { text: run(recs), mime, ext };
}
