/**
 * Bingo cards for the Toolbox: word cards (3 by 3 to 5 by 5), American 75-ball cards and British 90-ball tickets.
 *
 * A set of cards is a pure function of its setup and `seed`: nothing stores the cards themselves, so a reload, a
 * second device opening a saved set and the caller checking a winner all rebuild the same ones. Card `i` never
 * depends on how many cards were asked for, so printing ten more keeps the ones already handed out.
 *
 * The order of calls is separate and never derived from the seed: every draw comes from `crypto` (lib/toolbox/random.ts).
 */

import { mulberry32 } from '@/lib/core/rng';
import { parseEntries } from '@/lib/toolbox/picker';
import { cryptoWords, randomInt, secureShuffle, type WordSource } from '@/lib/toolbox/random';

export type BingoKind = 'words' | 'balls75' | 'balls90';
export const BINGO_KINDS: readonly BingoKind[] = ['words', 'balls75', 'balls90'];
export type BingoSize = 3 | 4 | 5;
export const BINGO_SIZES: readonly BingoSize[] = [3, 4, 5];
/** What wins: one line, two lines, the four corners, or every square. */
export type BingoGoal = 'line' | 'two-lines' | 'corners' | 'full';
export const BINGO_GOALS: readonly BingoGoal[] = ['line', 'two-lines', 'corners', 'full'];

export const BINGO_LIMITS = { cards: 200, items: 500, title: 80, header: 24, freeText: 40, text: 40_000 } as const;
export const DEFAULT_ACCENT = '#b33507';

export interface BingoSetup {
  kind: BingoKind;
  title: string;
  /** Letters over the columns when there is one per column, a banner across the card otherwise. */
  header: string;
  /** The word list as typed. */
  text: string;
  size: BingoSize;
  /** The free centre square. A 4 by 4 card has no centre, and a 90-ball ticket has no free square. */
  free: boolean;
  /** What the free square says; empty means the page's own word for it. */
  freeText: string;
  cards: number;
  /** `#rrggbb`. */
  accent: string;
  goal: BingoGoal;
  seed: string;
}

/** Saved sets leave out what equals these (`storedSetup`), so changing one changes every set saved without it. */
export const DEFAULT_SETUP: BingoSetup = {
  kind: 'words',
  title: '',
  header: 'BINGO',
  text: '',
  size: 5,
  free: true,
  freeText: '',
  cards: 10,
  accent: DEFAULT_ACCENT,
  goal: 'line',
  seed: 'start',
};

/** A square: something to call, the free centre, or a ticket's empty space. */
export type BingoCell = { type: 'item'; value: string } | { type: 'free' } | { type: 'blank' };

export interface BingoCard {
  rows: number;
  cols: number;
  /** Row by row. */
  cells: BingoCell[];
}

/* ── The list ─────────────────────────────────────────────────────────────────────────────────────────────────── */

/**
 * The squares in a typed list: one per line, repeats dropped whatever their case. A list pasted as a single line with
 * commas or semicolons is split on those instead.
 */
export function parseBingoItems(text: string): string[] {
  const lines = text.split(/\r?\n/).filter((line) => line.trim());
  const only = lines.length === 1 ? (lines[0] ?? '') : '';
  const source = /[,;]/.test(only) ? only.split(/[,;]/).join('\n') : text;
  return parseEntries(source, { dedupe: true }).slice(0, BINGO_LIMITS.items);
}

/** Whether this setup's cards carry a free centre. */
export function hasFreeSquare(setup: Pick<BingoSetup, 'kind' | 'size' | 'free'>): boolean {
  if (setup.kind === 'balls90') return false;
  return setup.free && (setup.kind === 'balls75' || setup.size % 2 === 1);
}

/** How many different squares a word card needs. */
export function itemsNeeded(setup: Pick<BingoSetup, 'kind' | 'size' | 'free'>): number {
  return setup.size * setup.size - (hasFreeSquare(setup) ? 1 : 0);
}

/** Everything that can be called: the word list, or the numbers of the game. */
export function callPool(setup: Pick<BingoSetup, 'kind' | 'text'>): string[] {
  if (setup.kind === 'words') return parseBingoItems(setup.text);
  return Array.from({ length: setup.kind === 'balls75' ? 75 : 90 }, (_, i) => String(i + 1));
}

/** The letter a 75-ball number is called with: B 1 to 15, I 16 to 30, and so on. Empty for the other games. */
export function callLetter(kind: BingoKind, value: string): string {
  return kind === 'balls75' ? ('BINGO'[Math.floor((Number(value) - 1) / 15)] ?? '') : '';
}

/* ── Dealing ──────────────────────────────────────────────────────────────────────────────────────────────────── */

/** A new seed: eight characters without look-alikes. */
export function newSeed(source: WordSource = cryptoWords): string {
  const alphabet = 'abcdefghjkmnpqrstuvwxyz23456789';
  return Array.from({ length: 8 }, () => alphabet[randomInt(alphabet.length, source)]).join('');
}

/** A repeatable word source for one card: the site's seeded generator, started from an FNV-1a hash of the key. */
function wordsFor(key: string): WordSource {
  let h = 2166136261;
  for (let i = 0; i < key.length; i++) h = Math.imul(h ^ key.charCodeAt(i), 16777619);
  const rand = mulberry32(h);
  return () => rand() * 0x1_0000_0000;
}

const item = (value: string): BingoCell => ({ type: 'item', value });

function wordCard(pool: readonly string[], size: BingoSize, free: boolean, source: WordSource): BingoCard {
  const picks = secureShuffle(pool, source).slice(0, size * size - (free ? 1 : 0));
  const cells = picks.map(item);
  if (free) cells.splice(Math.floor((size * size) / 2), 0, { type: 'free' });
  return { rows: size, cols: size, cells };
}

function card75(free: boolean, source: WordSource): BingoCard {
  const columns = Array.from({ length: 5 }, (_, c) =>
    secureShuffle(
      Array.from({ length: 15 }, (_, i) => String(c * 15 + i + 1)),
      source,
    ).slice(0, 5),
  );
  const cells = Array.from({ length: 25 }, (_, i): BingoCell =>
    free && i === 12 ? { type: 'free' } : item(columns[i % 5]?.[Math.floor(i / 5)] ?? ''),
  );
  return { rows: 5, cols: 5, cells };
}

/** The numbers of a 90-ball ticket's column: 1 to 9, 10 to 19, and so on, with 90 in the last. */
function ticketColumn(c: number): number[] {
  const from = c === 0 ? 1 : c * 10;
  const to = c === 8 ? 90 : c * 10 + 9;
  return Array.from({ length: to - from + 1 }, (_, i) => from + i);
}

/** Three rows of nine: five numbers in every row, one to three in every column, rising down the column. */
function ticket90(source: WordSource): BingoCard {
  const counts = Array.from({ length: 9 }, () => 1);
  for (let left = 6; left > 0;) {
    const c = randomInt(9, source);
    if ((counts[c] ?? 3) >= 3) continue;
    counts[c] = (counts[c] ?? 0) + 1;
    left--;
  }
  const cells: BingoCell[] = Array.from({ length: 27 }, () => ({ type: 'blank' }));
  const room = [5, 5, 5];
  // Fullest columns first, each into the rows with the most room left: that always ends at five a row.
  const order = secureShuffle([0, 1, 2, 3, 4, 5, 6, 7, 8], source).sort((a, b) => (counts[b] ?? 0) - (counts[a] ?? 0));
  for (const c of order) {
    const rows = secureShuffle([0, 1, 2], source)
      .sort((a, b) => (room[b] ?? 0) - (room[a] ?? 0))
      .slice(0, counts[c])
      .sort((a, b) => a - b);
    const numbers = secureShuffle(ticketColumn(c), source)
      .slice(0, rows.length)
      .sort((a, b) => a - b);
    rows.forEach((r, i) => {
      room[r] = (room[r] ?? 0) - 1;
      cells[r * 9 + c] = item(String(numbers[i]));
    });
  }
  return { rows: 3, cols: 9, cells };
}

/** The setup's cards, no two alike while the list allows it. Empty when a word list is too short for one card. */
export function dealCards(setup: BingoSetup): BingoCard[] {
  const pool = setup.kind === 'words' ? callPool(setup) : [];
  if (setup.kind === 'words' && pool.length < itemsNeeded(setup)) return [];
  const free = hasFreeSquare(setup);
  const seen = new Set<string>();
  const out: BingoCard[] = [];
  for (let i = 0; i < Math.min(setup.cards, BINGO_LIMITS.cards); i++) {
    const source = wordsFor(`${setup.seed}:${i}`);
    for (let attempt = 0; ; attempt++) {
      const card =
        setup.kind === 'words'
          ? wordCard(pool, setup.size, free, source)
          : setup.kind === 'balls75'
            ? card75(free, source)
            : ticket90(source);
      const key = JSON.stringify(card.cells);
      if (seen.has(key) && attempt < 50) continue;
      seen.add(key);
      out.push(card);
      break;
    }
  }
  return out;
}

/** Changes when, and only when, a change of setup deals different cards. A game in progress belongs to one key. */
export function dealKey(setup: BingoSetup): string {
  const { kind, seed } = setup;
  if (kind === 'balls90') return JSON.stringify([kind, seed]);
  if (kind === 'balls75') return JSON.stringify([kind, seed, setup.free]);
  return JSON.stringify([kind, seed, setup.size, hasFreeSquare(setup), parseBingoItems(setup.text)]);
}

/** One letter per column, or null when the header is a banner (or empty). */
export function headerLetters(header: string, cols: number): string[] | null {
  const letters = Array.from(header.trim());
  return letters.length === cols && !letters.some((l) => /\s/.test(l)) ? letters : null;
}

/* ── Winning ──────────────────────────────────────────────────────────────────────────────────────────────────── */

/** Every line of a card as cell indexes: rows, and on a square card its columns and diagonals too. */
export function cardLines(card: BingoCard): number[][] {
  const { rows, cols, cells } = card;
  const lines = Array.from({ length: rows }, (_, r) => Array.from({ length: cols }, (_, c) => r * cols + c));
  if (rows === cols) {
    for (let c = 0; c < cols; c++) lines.push(Array.from({ length: rows }, (_, r) => r * cols + c));
    lines.push(Array.from({ length: rows }, (_, i) => i * cols + i));
    lines.push(Array.from({ length: rows }, (_, i) => i * cols + (cols - 1 - i)));
  }
  return lines.map((line) => line.filter((i) => cells[i]?.type !== 'blank'));
}

/** The goals a kind of card can be played to. A ticket has no meaningful corners. */
export function goalsFor(kind: BingoKind): BingoGoal[] {
  return kind === 'balls90' ? ['line', 'two-lines', 'full'] : [...BINGO_GOALS];
}

/** The goal in force: a goal the card cannot be played to falls back to a line. */
export function goalOf(setup: Pick<BingoSetup, 'kind' | 'goal'>): BingoGoal {
  return goalsFor(setup.kind).includes(setup.goal) ? setup.goal : 'line';
}

/**
 * How many squares a card still needs for `goal` (0 when it has won), and the squares of the win. `marked` is asked
 * about item squares only: the free square always counts.
 */
export function cardProgress(
  card: BingoCard,
  goal: BingoGoal,
  marked: (index: number, value: string) => boolean,
): { missing: number; cells: number[] } {
  const isOpen = (i: number) => {
    const cell = card.cells[i];
    return cell?.type === 'item' && !marked(i, cell.value);
  };
  const missingIn = (cells: readonly number[]) => cells.filter(isOpen).length;
  const best = (candidates: readonly number[][]) => {
    let missing = Number.POSITIVE_INFINITY;
    for (const cells of candidates) missing = Math.min(missing, missingIn(cells));
    // Several can be complete at once (a row and a column); all of them light up.
    const won = missing === 0 ? candidates.filter((cells) => missingIn(cells) === 0).flat() : [];
    return { missing, cells: [...new Set(won)].sort((a, b) => a - b) };
  };
  const lines = cardLines(card);
  switch (goal) {
    case 'line':
      return best(lines);
    case 'two-lines':
      return best(lines.flatMap((a, i) => lines.slice(i + 1).map((b) => [...new Set([...a, ...b])])));
    case 'corners':
      return best([
        [0, card.cols - 1, (card.rows - 1) * card.cols, card.rows * card.cols - 1].filter(
          (i) => card.cells[i]?.type !== 'blank',
        ),
      ]);
    case 'full':
      return best([card.cells.flatMap((cell, i) => (cell.type === 'blank' ? [] : [i]))]);
  }
}

/** The next call, or null when everything has been called. */
export function drawCall(
  pool: readonly string[],
  called: readonly string[],
  source: WordSource = cryptoWords,
): string | null {
  const done = new Set(called);
  const left = pool.filter((value) => !done.has(value));
  return left.length ? (left[randomInt(left.length, source)] ?? null) : null;
}

/* ── Fitting text in a square ─────────────────────────────────────────────────────────────────────────────────── */

/** Text width in ems without a canvas: wide scripts take a full em, capitals and digits more than small letters. */
export function estimateWidth(text: string): number {
  let ems = 0;
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0;
    if (code >= 0x1100 && !(code >= 0x1e00 && code <= 0x2bff)) ems += 1.05;
    // Hebrew, Arabic and the Indic scripts: often set in a fallback face that runs wide.
    else if (code >= 0x0590 && code < 0x0e00) ems += 0.82;
    else if (/[\sil.,'|!:;ijtfI()]/.test(ch)) ems += 0.34;
    else if (/[mwMW@%]/.test(ch)) ems += 0.95;
    else if (/\p{Lu}|\p{N}/u.test(ch)) ems += 0.7;
    else ems += 0.58;
  }
  return ems;
}

export interface FittedText {
  /** Font size as a share of the square's width. */
  size: number;
  lines: string[];
}

const LINE_HEIGHT = 1.15;
const FIT_STEPS = [0.44, 0.38, 0.32, 0.27, 0.23, 0.2, 0.175, 0.155, 0.138, 0.122, 0.108, 0.096, 0.085];

/** Break `text` into lines no wider than `width` ems, splitting a word only when it is wider than a line itself. */
export function wrapText(
  text: string,
  width: number,
  measure: (s: string) => number = estimateWidth,
): { lines: string[]; split: boolean } {
  const lines: string[] = [];
  let split = false;
  let line = '';
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const joined = line ? `${line} ${word}` : word;
    if (measure(joined) <= width) {
      line = joined;
      continue;
    }
    if (line) lines.push(line);
    line = '';
    for (const ch of word) {
      if (line && measure(line + ch) > width) {
        lines.push(line);
        line = '';
        // Chinese and Japanese break between any two characters; anything else is a word cut in half.
        if ((ch.codePointAt(0) ?? 0) < 0x2e80) split = true;
      }
      line += ch;
    }
  }
  if (line) lines.push(line);
  return { lines, split };
}

/**
 * The largest type that fits `text` in a square `height` times as tall as it is wide, and its lines. Text too long even
 * for the smallest step is cut with an ellipsis. `measure` returns ems; the canvas passes its own.
 */
export function fitText(
  text: string,
  {
    max = 0.23,
    height = 1,
    measure = estimateWidth,
  }: { max?: number; height?: number; measure?: (s: string) => number } = {},
): FittedText {
  const fits = FIT_STEPS.filter((size) => size <= max);
  // First without cutting any word, then allowing it.
  for (const allowSplit of [false, true]) {
    for (const size of fits) {
      const { lines, split } = wrapText(text, 0.88 / size, measure);
      if ((allowSplit || !split) && lines.length * size * LINE_HEIGHT <= height * 0.9) return { size, lines };
    }
  }
  const size = fits.at(-1) ?? 0.085;
  const lines = wrapText(text, 0.88 / size, measure).lines.slice(0, Math.floor((height * 0.9) / (size * LINE_HEIGHT)));
  const last = lines.length - 1;
  lines[last] = `${Array.from(lines[last] ?? '')
    .slice(0, -1)
    .join('')}…`;
  return { size, lines };
}

/* ── Saved and shared setups ──────────────────────────────────────────────────────────────────────────────────── */

const oneOf = <T>(options: readonly T[], value: unknown, fallback: T): T =>
  options.includes(value as T) ? (value as T) : fallback;
const str = (value: unknown, max: number, fallback = ''): string =>
  typeof value === 'string' ? value.slice(0, max) : fallback;

/** A setup from storage or a link. Nothing in it is trusted: each field is checked and falls back on its own. */
export function parseSetup(value: unknown): BingoSetup {
  const o = (typeof value === 'object' && value !== null ? value : {}) as Record<string, unknown>;
  const cards = typeof o.cards === 'number' && Number.isFinite(o.cards) ? Math.floor(o.cards) : DEFAULT_SETUP.cards;
  return {
    kind: oneOf(BINGO_KINDS, o.kind, DEFAULT_SETUP.kind),
    title: str(o.title, BINGO_LIMITS.title),
    header: str(o.header, BINGO_LIMITS.header, DEFAULT_SETUP.header),
    text: str(o.text, BINGO_LIMITS.text),
    size: oneOf(BINGO_SIZES, o.size, DEFAULT_SETUP.size),
    free: typeof o.free === 'boolean' ? o.free : DEFAULT_SETUP.free,
    freeText: str(o.freeText, BINGO_LIMITS.freeText),
    cards: Math.max(1, Math.min(BINGO_LIMITS.cards, cards)),
    accent: typeof o.accent === 'string' && /^#[0-9a-f]{6}$/i.test(o.accent) ? o.accent : DEFAULT_ACCENT,
    goal: oneOf(BINGO_GOALS, o.goal, DEFAULT_SETUP.goal),
    seed: typeof o.seed === 'string' && /^[a-z0-9]{1,16}$/.test(o.seed) ? o.seed : DEFAULT_SETUP.seed,
  };
}

/** What a saved set keeps of its setup: what its kind uses and the defaults do not say. The title has its own column. */
export function storedSetup(setup: BingoSetup): Partial<BingoSetup> {
  const { kind, seed, header, cards, accent, goal } = setup;
  const used: Partial<BingoSetup> = { kind, seed, header, cards, accent, goal };
  if (kind === 'words') Object.assign(used, { size: setup.size, text: parseBingoItems(setup.text).join('\n') });
  if (hasFreeSquare({ ...setup, free: true })) used.free = setup.free;
  if (hasFreeSquare(setup)) used.freeText = setup.freeText;
  return Object.fromEntries(
    Object.entries(used).filter(([key, value]) => key === 'seed' || value !== DEFAULT_SETUP[key as keyof BingoSetup]),
  );
}

/** What a set is drawn by where sets are listed: its first card, and what that card looks like. */
export type BingoFace = Pick<BingoSetup, 'header' | 'freeText' | 'accent' | 'seed'> & {
  /** Null while the list is too short for a card. */
  card: BingoCard | null;
};

export function faceOf(setup: BingoSetup): BingoFace {
  const { header, freeText, accent, seed } = setup;
  return { header, freeText, accent, seed, card: dealCards({ ...setup, cards: 1 })[0] ?? null };
}

/* ── Two people on one set ────────────────────────────────────────────────────────────────────────────────────────── */

const linesOf = (text: string): string[] => {
  const lines = text.split(/\r?\n/);
  return lines.length === 1 && /[,;]/.test(text) ? parseBingoItems(text) : lines;
};

/**
 * What I typed, put on top of what someone else saved: their list, less the squares I took out, with the squares I added
 * after the ones I put them after. Blank lines are mine too, so a line being started is not taken away.
 */
function mergeText(base: string, mine: string, theirs: string): string {
  if (theirs === base || theirs === mine) return mine;
  const had = new Set(linesOf(base).map((line) => line.trim()));
  const lines = linesOf(mine);
  const kept = new Set(lines.map((line) => line.trim()));
  const out = linesOf(theirs).filter((line) => !had.has(line.trim()) || kept.has(line.trim()));
  let at = 0;
  for (const line of lines) {
    const found = line.trim() ? out.findIndex((other) => other.trim() === line.trim()) : -1;
    if (found >= 0) at = found + 1;
    else if (!line.trim() || !had.has(line.trim())) out.splice(at++, 0, line);
  }
  return out.join('\n').slice(0, BINGO_LIMITS.text);
}

/** Two people's changes to the set they both started from. Where both changed the same setting, mine stands. */
export function mergeSetups(base: BingoSetup, mine: BingoSetup, theirs: BingoSetup): BingoSetup {
  const out = { ...theirs };
  const keep = <K extends keyof BingoSetup>(key: K) => {
    if (mine[key] !== base[key]) out[key] = mine[key];
  };
  for (const key of Object.keys(mine) as (keyof BingoSetup)[]) if (key !== 'text') keep(key);
  out.text = mergeText(base.text, mine.text, theirs.text);
  return out;
}

/** A setup as it comes back once saved. */
export const savedSetup = (setup: BingoSetup): BingoSetup =>
  parseSetup({ ...storedSetup(setup), title: setup.title.trim() });

/** Whether two setups are the same set once saved: the list is compared as squares, so a blank line is no change. */
export function sameSetup(a: BingoSetup, b: BingoSetup): boolean {
  return JSON.stringify(savedSetup(a)) === JSON.stringify(savedSetup(b));
}

/** Where the caret belongs once `before` became `after` under it: on the same line, as far along. */
export function keepCaret(before: string, after: string, caret: number): number {
  const lines = before.slice(0, caret).split('\n');
  const column = lines.at(-1)?.length ?? 0;
  const row = lines.length - 1;
  const all = before.split('\n');
  const line = all[row] ?? '';
  let nth = all.slice(0, row).filter((other) => other === line).length;
  let start = 0;
  for (const other of after.split('\n')) {
    if (other === line && nth-- === 0) return start + column;
    start += other.length + 1;
  }
  return Math.min(caret, after.length);
}

/** A game in progress: the calls so far and the squares marked on each card, for one `dealKey`. */
export interface BingoPlay {
  key: string;
  called: string[];
  marks: Record<number, number[]>;
}

export const emptyPlay = (key: string): BingoPlay => ({ key, called: [], marks: {} });

export function parsePlay(value: unknown): BingoPlay {
  const o = (typeof value === 'object' && value !== null ? value : {}) as Record<string, unknown>;
  const marks: Record<number, number[]> = {};
  if (typeof o.marks === 'object' && o.marks !== null) {
    for (const [card, cells] of Object.entries(o.marks)) {
      if (!/^\d{1,3}$/.test(card) || !Array.isArray(cells)) continue;
      marks[Number(card)] = cells.filter((c): c is number => Number.isInteger(c) && c >= 0 && c < 27);
    }
  }
  return {
    key: typeof o.key === 'string' ? o.key : '',
    called: Array.isArray(o.called) ? o.called.filter((c): c is string => typeof c === 'string') : [],
    marks,
  };
}

/* ── Share links ──────────────────────────────────────────────────────────────────────────────────────────────────── */

/** A saved set's id: ten characters without look-alikes. */
export const BINGO_ID_ALPHABET = '23456789abcdefghjkmnpqrstuvwxyz';
export const BINGO_ID_LENGTH = 10;

/** A set's page, or one card of it (counted from 0) when it is for a player. */
export function bingoPath(id: string, card?: number): string {
  return `/tools/bingo/${id}${card === undefined ? '' : `?card=${card + 1}`}`;
}

/**
 * Links from before a set had its own page: `/tools/bingo#<id>-<card>`, and before that the whole set packed into the
 * hash (`packed`, read by bingo-link.ts). The card is counted from 0. Null for any other hash.
 */
export function readBingoHash(hash: string): { id: string; packed: boolean; card: number | null } | null {
  const cardOf = (value: string | null | undefined) =>
    value && /^[1-9]\d{0,2}$/.test(value) ? Number(value) - 1 : null;
  const saved = /^#([2-9a-hjkmnp-z]{10})(?:-(\d+))?$/.exec(hash);
  if (saved?.[1]) return { id: saved[1], packed: false, card: cardOf(saved[2]) };
  const params = new URLSearchParams(hash.replace(/^#/, ''));
  const packed = params.get('set');
  return packed ? { id: packed, packed: true, card: cardOf(params.get('card')) } : null;
}
