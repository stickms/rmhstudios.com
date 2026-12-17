/**
 * Rebar & Rutabaga, the reservation book's almanac (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Reservations"): each night's moon, the
 * weeks of the open month, and the Swedish produce in season in each of them. Pure: every function takes the date it
 * is asked about, so the server renders the open month for the render date and the client recomputes it.
 *
 * Methods, named so they can be checked (sources in components/rebar-rutabaga/sources/reservations.md):
 *   - A night's moon is the Moon's mean age at 17:30 UTC that day (18:30 in Göteborg in winter, 19:30 in summer: the
 *     first seating), from `moonAt` in `home-almanac.ts` (Meeus, chapter 49, mean synodic month). Waxing while the
 *     age is under half a synodic month. The drawn shape is the lit part of the disc as seen from the north: the
 *     limb on the lit side and the terminator, an ellipse whose half-width is r·|1 − 2k| for a lit share k.
 *   - Weeks are ISO 8601 weeks (Monday first; week 1 holds the year's first Thursday), the numbering Swedish
 *     calendars print.
 *   - Produce in season is Arla's Swedish month-by-month calendar ("Säsongsmat – mat i säsong",
 *     https://www.arla.se/recept/inspiration/mat-i-sasong/, read 2026-12-17), one list per month. A week belongs to
 *     the month its Thursday falls in. What arrives and leaves at the turn of the month is the difference between
 *     that month's list and the next. The kitchen's pick of the week is a house choice (it rotates through the list).
 */
import { moonAt, SYNODIC_DAYS, type MoonPhase } from './home-almanac';
import { blobPoints, rng, type Pt } from './organic';

// ── the moon on a night ──────────────────────────────────────────────

export interface NightMoon {
  phase: MoonPhase;
  /** Lit share of the disc, whole per cent. */
  lit: number;
  waxing: boolean;
  /** Mean age in days. */
  age: number;
}

/** The moon at the first seating (17:30 UTC) of a service date `YYYY-MM-DD`. */
export function nightMoon(iso: string): NightMoon {
  const m = moonAt(new Date(`${iso}T17:30:00Z`));
  return { phase: m.phase, lit: m.lit, waxing: m.age < SYNODIC_DAYS / 2, age: m.age };
}

const r2 = (n: number) => Math.round(n * 100) / 100;

/**
 * The moon drawn for a night: a lumpy, spiky dark body and, on it, the lit part, which follows the same lumps along
 * its limb and ends in a ragged terminator (straight steps only). Coordinates in a 0..2r box centred on (r, r). Under
 * about 2 per cent lit there is no lit part (`light` is empty).
 */
export function moonShape({ lit, waxing, seed, r = 20 }: { lit: number; waxing: boolean; seed: number; r?: number }): { disc: string; light: string } {
  const body = blobPoints({ seed, cx: r, cy: r, r: r * 0.84, roughness: 0.28, spikes: 0.1, points: 56 });
  const disc = body.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${r2(x)} ${r2(y)}`).join('') + 'Z';
  const k = Math.max(0, Math.min(1, lit / 100));
  if (k < 0.02) return { disc, light: '' };
  const side = waxing ? 1 : -1;
  const wob = rng(seed + 11);
  // the limb: the body's own points on the lit side, top to bottom
  const limb = body
    .map(([x, y]) => ({ x, y, a: Math.atan2(y - r, side * (x - r)) }))
    .filter((p) => Math.abs(p.a) <= Math.PI / 2)
    .sort((p, q) => p.a - q.a);
  const top = limb[0]!;
  const bottom = limb[limb.length - 1]!;
  const pts: Pt[] = limb.map((p) => [p.x, p.y] as Pt);
  // the terminator, bottom to top, ragged: past half lit it bulges to the dark side
  const half = r * 0.84 * (1 - 2 * k);
  const n = 14;
  for (let i = n - 1; i > 0; i--) {
    const f = i / n;
    const y = top.y + (bottom.y - top.y) * f;
    const a = Math.asin(Math.max(-1, Math.min(1, (y - r) / (r * 0.84))));
    const jag = (wob() - 0.5) * r * 0.26 + (i % 2 ? 1 : -1) * r * 0.05;
    pts.push([r + side * (Math.cos(a) * half + jag), y]);
  }
  const light = pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${r2(x)} ${r2(y)}`).join('') + 'Z';
  return { disc, light };
}

// ── weeks ────────────────────────────────────────────────────────────

const DAY_MS = 86_400_000;
const utc = (iso: string) => Date.parse(`${iso}T00:00:00Z`);
const isoOf = (ms: number) => new Date(ms).toISOString().slice(0, 10);

/** The ISO 8601 week of a date: its year (which can differ from the date's) and number. */
export function isoWeek(iso: string): { year: number; week: number; thursday: string } {
  const t = utc(iso);
  const dow = (new Date(t).getUTCDay() + 6) % 7; // Monday 0
  const thu = t + (3 - dow) * DAY_MS;
  const year = new Date(thu).getUTCFullYear();
  const jan4 = Date.UTC(year, 0, 4);
  const jan4dow = (new Date(jan4).getUTCDay() + 6) % 7;
  const week1Mon = jan4 - jan4dow * DAY_MS;
  return { year, week: Math.floor((thu - 3 * DAY_MS - week1Mon) / (7 * DAY_MS)) + 1, thursday: isoOf(thu) };
}

export interface BookWeek {
  year: number;
  week: number;
  /** `YYYY-MM`: the month the week's Thursday falls in, whose produce list it reads. */
  month: string;
  /** The service dates of this week that are in the list given, in order. */
  nights: string[];
}

/** Service dates grouped into their ISO weeks, in order. */
export function weeksOf(dates: readonly string[]): BookWeek[] {
  const out: BookWeek[] = [];
  for (const d of dates) {
    const w = isoWeek(d);
    const last = out[out.length - 1];
    if (last && last.year === w.year && last.week === w.week) last.nights.push(d);
    else out.push({ year: w.year, week: w.week, month: w.thursday.slice(0, 7), nights: [d] });
  }
  return out;
}

// ── produce ──────────────────────────────────────────────────────────

/** Every crop the calendar names, by a stable id; `sv` is its Swedish name as the calendar prints it. */
export const PRODUCE_SV = {
  brysselkal: 'brysselkål',
  champinjon: 'champinjon',
  gronkal: 'grönkål',
  jordartskocka: 'jordärtskocka',
  kalrot: 'kålrot',
  lok: 'lök',
  morot: 'morötter',
  vitkal: 'vitkål',
  palsternacka: 'palsternacka',
  potatis: 'potatis',
  rotselleri: 'rotselleri',
  rattika: 'rättika',
  rodbeta: 'rödbetor',
  pepparrot: 'pepparrot',
  polkabeta: 'polkabeta',
  rodkal: 'rödkål',
  gulbeta: 'gulbeta',
  persiljerot: 'persiljerot',
  gurka: 'gurka',
  aubergine: 'aubergine',
  nasslor: 'nässlor',
  persilja: 'persilja',
  purjolok: 'purjolök',
  rabarber: 'rabarber',
  ramslok: 'ramslök',
  sparris: 'sparris',
  tomat: 'tomat',
  apple: 'äpplen',
  farskpotatis: 'färskpotatis',
  graslok: 'gräslök',
  ruccola: 'ruccola',
  radisor: 'rädisor',
  spenat: 'spenat',
  spetskal: 'spetskål',
  blomkal: 'blomkål',
  broccoli: 'broccoli',
  chili: 'chili',
  dill: 'dill',
  flader: 'fläder',
  fankal: 'fänkål',
  jordgubbar: 'jordgubbar',
  selleri: 'selleri',
  arter: 'ärter',
  bigarraer: 'bigarråer',
  blabar: 'blåbär',
  bondbona: 'bondböna',
  brytbona: 'brytböna',
  fikon: 'fikon',
  hallon: 'hallon',
  kantareller: 'kantareller',
  kronartskocka: 'kronärtskocka',
  korsbar: 'körsbär',
  savoykal: 'savoykål',
  sockerarta: 'sockerärta',
  zucchini: 'zucchini',
  havtorn: 'havtorn',
  karljohan: 'Karl Johan-svamp',
  krondill: 'krondill',
  lingon: 'lingon',
  majrova: 'majrova',
  majs: 'majs',
  plommon: 'plommon',
  squash: 'squash',
  kalrabbi: 'kålrabbi',
  pumpa: 'pumpa',
  kastanjer: 'kastanjer',
  nypon: 'nypon',
  paron: 'päron',
  sallat: 'sallat',
  stjalkselleri: 'stjälkselleri',
  gullok: 'gul lök',
  rodlok: 'rödlök',
  svartrot: 'svartrot',
  endive: 'endive',
} as const;

export type ProduceId = keyof typeof PRODUCE_SV;

/** Arla's calendar, January to December, in the calendar's order. */
export const PRODUCE_BY_MONTH: readonly (readonly ProduceId[])[] = [
  ['brysselkal', 'champinjon', 'gronkal', 'jordartskocka', 'kalrot', 'lok', 'morot', 'vitkal', 'palsternacka', 'potatis', 'rotselleri', 'rattika', 'rodbeta', 'pepparrot', 'polkabeta', 'rodkal'],
  ['brysselkal', 'champinjon', 'gronkal', 'gulbeta', 'jordartskocka', 'kalrot', 'lok', 'morot', 'palsternacka', 'pepparrot', 'persiljerot', 'potatis', 'rotselleri', 'rodbeta', 'rodkal', 'vitkal'],
  ['gronkal', 'gurka', 'jordartskocka', 'kalrot', 'lok', 'morot', 'palsternacka', 'potatis', 'rotselleri', 'rodbeta', 'vitkal'],
  ['aubergine', 'gurka', 'lok', 'morot', 'nasslor', 'palsternacka', 'persilja', 'potatis', 'purjolok', 'rabarber', 'ramslok', 'rotselleri', 'sparris', 'tomat', 'apple'],
  ['farskpotatis', 'gurka', 'graslok', 'lok', 'palsternacka', 'pepparrot', 'rabarber', 'ramslok', 'ruccola', 'radisor', 'sparris', 'spenat', 'spetskal', 'tomat'],
  ['blomkal', 'broccoli', 'chili', 'dill', 'flader', 'fankal', 'farskpotatis', 'gurka', 'jordgubbar', 'lok', 'morot', 'persilja', 'ruccola', 'ramslok', 'selleri', 'sparris', 'spetskal', 'tomat', 'arter'],
  ['bigarraer', 'blomkal', 'blabar', 'bondbona', 'broccoli', 'brytbona', 'fikon', 'flader', 'farskpotatis', 'gurka', 'hallon', 'jordgubbar', 'kantareller', 'kronartskocka', 'korsbar', 'morot', 'savoykal', 'selleri', 'sockerarta', 'tomat', 'zucchini'],
  ['bigarraer', 'blomkal', 'blabar', 'bondbona', 'broccoli', 'brytbona', 'fikon', 'fankal', 'graslok', 'gurka', 'hallon', 'havtorn', 'karljohan', 'krondill', 'kronartskocka', 'lingon', 'majrova', 'majs', 'morot', 'pepparrot', 'plommon', 'potatis', 'purjolok', 'selleri', 'squash', 'tomat', 'zucchini', 'arter'],
  ['blomkal', 'broccoli', 'fikon', 'fankal', 'farskpotatis', 'gulbeta', 'gurka', 'kantareller', 'kronartskocka', 'kalrabbi', 'kalrot', 'lok', 'palsternacka', 'pepparrot', 'plommon', 'polkabeta', 'pumpa', 'purjolok', 'ruccola', 'rodbeta', 'selleri', 'spenat', 'tomat'],
  ['blomkal', 'broccoli', 'fankal', 'gulbeta', 'gurka', 'hallon', 'havtorn', 'kantareller', 'kastanjer', 'kronartskocka', 'kalrabbi', 'kalrot', 'korsbar', 'lingon', 'lok', 'morot', 'nypon', 'palsternacka', 'pepparrot', 'persilja', 'plommon', 'polkabeta', 'potatis', 'pumpa', 'purjolok', 'paron', 'rotselleri', 'rattika', 'rodbeta', 'rodkal', 'sallat', 'savoykal', 'selleri', 'spetskal', 'stjalkselleri', 'tomat', 'vitkal', 'apple'],
  ['blomkal', 'brysselkal', 'dill', 'gronkal', 'gullok', 'jordartskocka', 'kantareller', 'kastanjer', 'kalrot', 'lok', 'morot', 'palsternacka', 'persilja', 'potatis', 'pumpa', 'purjolok', 'rotselleri', 'rodlok', 'rodbeta', 'rodkal', 'savoykal', 'spetskal', 'svartrot', 'vitkal', 'apple'],
  ['brysselkal', 'endive', 'gronkal', 'jordartskocka', 'kastanjer', 'kalrot', 'morot', 'pumpa', 'rotselleri', 'rattika', 'rodbeta', 'rodkal', 'savoykal', 'spetskal', 'svartrot', 'vitkal', 'apple'],
];

const monthIndex = (ym: string) => Number(ym.slice(5, 7)) - 1;

/** The calendar's list for a `YYYY-MM`. */
export const produceIn = (ym: string): readonly ProduceId[] => PRODUCE_BY_MONTH[monthIndex(ym)]!;

export interface WeekProduce {
  /** Everything in season that week. */
  inSeason: readonly ProduceId[];
  /** The kitchen's pick of the week (house). */
  pick: ProduceId;
  /** At the last week of a month: what the next month's list adds, and what it drops. Empty otherwise. */
  arriving: ProduceId[];
  leaving: ProduceId[];
}

const nextYm = (ym: string) => {
  const m = monthIndex(ym);
  const y = Number(ym.slice(0, 4));
  return m === 11 ? `${y + 1}-01` : `${y}-${String(m + 2).padStart(2, '0')}`;
};

/** What is in season in a week; `last` marks the last week shown of its month. */
export function weekProduce(w: BookWeek, last: boolean): WeekProduce {
  const list = produceIn(w.month);
  const pick = list[(w.week * 5) % list.length]!;
  if (!last) return { inSeason: list, pick, arriving: [], leaving: [] };
  const next = produceIn(nextYm(w.month));
  return { inSeason: list, pick, arriving: next.filter((p) => !list.includes(p)), leaving: list.filter((p) => !next.includes(p)) };
}
