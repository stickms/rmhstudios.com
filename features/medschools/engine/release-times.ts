/**
 * "Favourite times" (owner 2026-12-04): the time of day a school usually sends each kind of result, read from the
 * times members REPORTED it. Pure and client-safe; the server runs it and sends only the windows.
 *
 * The reports are self-reported, so the data is noisy: a member posts minutes or hours after the email, some post the
 * next morning, a few get the time wrong. The model is built to find where the bulk of reports cluster and to ignore
 * that noise rather than average it in:
 *
 * 1. Each report is a minute of the day in the school's zone (`releaseZoneOf`), on a 1440-minute circle (a cluster that
 *    straddles midnight stays one cluster). A report weighs `1 / sqrt(reports that day)`, so one huge wave day cannot
 *    drown out a habit seen on many days, while a busy day still counts for more than a quiet one.
 * 2. A wrapped Gaussian kernel density estimate smooths the weighted histogram. The bandwidth follows the usual
 *    `n^(-1/5)` rate on the effective sample size, scaled to an hour and clamped to 10-30 minutes: wide enough that a
 *    handful of reports does not make spikes, narrow enough that two releases an hour apart stay apart.
 * 3. The 50% highest-density region (HDR) of that density is where the bulk is: the smallest set of minutes holding
 *    half the weight. Its connected stretches (gaps under 20 minutes closed) are the candidate windows, so a school
 *    with two habits (a morning batch and an afternoon batch) shows both. When the HDR is longer than six hours the
 *    reports are spread through the day and there is no favourite time to show.
 * 4. The HDR is the core of each cluster, so a school that sends results evenly over an hour would read as its middle
 *    half hour. Each stretch is therefore grown outward while the density stays above a quarter of the stretch's own
 *    peak (`RELEASE_EDGE_LEVEL`): the cluster's full extent, but never the noise floor between clusters.
 * 5. Inside each cluster the window drawn is the shortest interval holding 80% of its reports (the "shorth"), which
 *    trims the kernel's smoothing back to where reports actually are; the peak is the density's maximum.
 *    A window needs `RELEASE_WINDOW_MIN_REPORTS` reports on `RELEASE_MIN_DAYS` different days: one busy afternoon is
 *    a wave, not a habit.
 *
 * Counts and windows only leave the server: never a report's own time or day.
 */
import { K_FLOOR } from './public-read';

/** Minutes in a day: the circle every time lives on. */
export const DAY_MINUTES = 1440;

/** The result types a school sends (WITHDRAWN is the applicant's own act, so it has no favourite time). */
export const RELEASE_TYPES = ['INTERVIEW', 'SECONDARY', 'ACCEPTANCE', 'WAITLIST', 'REJECTION', 'HOLD'] as const;
export type ReleaseTypeId = (typeof RELEASE_TYPES)[number];

/** Fewer timed reports than this and nothing is estimated (the arrivals chart's own minimum). */
export const RELEASE_MIN_REPORTS = 10;
/** A window must be seen on at least this many different days to be a habit. */
export const RELEASE_MIN_DAYS = 2;
/** A window must hold at least this many reports (the site's k floor). */
export const RELEASE_WINDOW_MIN_REPORTS = K_FLOOR;
/** A window must hold at least this share of the type's reports. */
export const RELEASE_MIN_WINDOW_SHARE = 0.1;
/** The share of the density the highest-density region holds. */
export const RELEASE_HDR_MASS = 0.5;
/** An HDR longer than this (minutes) means the reports are spread out: no favourite time. */
export const RELEASE_MAX_SPREAD = 6 * 60;
/** Two HDR stretches closer than this (minutes) are one window. */
export const RELEASE_MERGE_GAP = 20;
/** A cluster extends from its HDR core while the density is at least this share of the core's peak. */
export const RELEASE_EDGE_LEVEL = 0.25;
/** How far (minutes) a cluster may extend past its core on each side. */
const RELEASE_EDGE_REACH = 120;
/** The share of a stretch's reports its window holds. */
export const RELEASE_CORE_MASS = 0.8;
/** At most this many windows per type, the largest first. */
export const RELEASE_MAX_WINDOWS = 3;
/** Bandwidth bounds and reference scale, in minutes. */
export const RELEASE_BW_MIN = 10;
export const RELEASE_BW_MAX = 30;
const RELEASE_BW_SCALE = 60;
/** The last cycles pooled (the current one and the two before it): a school's habits change slowly, but they change. */
export const RELEASE_CYCLES = 3;

/** One group of the server's query: a calendar day in the school's zone, a minute of that day, how many reports. */
export interface ReleaseGroup {
  day: string;
  minute: number;
  n: number;
}

export interface ReleaseWindow {
  /** Minute of the day in the school's zone where the window starts and ends (`end` may be less than `start`: it wraps). */
  start: number;
  end: number;
  /** The density's peak inside the window. */
  peak: number;
  /** Reports inside the window, and on how many different days. */
  reports: number;
  days: number;
  /** `reports` over every timed report of the type, 0 to 1, two decimals. */
  share: number;
}

export type ReleaseVerdict = 'windows' | 'spread' | 'thin';

export interface ReleaseEstimate {
  reports: number;
  days: number;
  /** `windows`: favourite times found; `spread`: enough reports but no cluster; `thin`: too few to say. */
  verdict: ReleaseVerdict;
  windows: ReleaseWindow[];
}

const mod = (m: number): number => ((m % DAY_MINUTES) + DAY_MINUTES) % DAY_MINUTES;

/** Minutes from `a` forward to `b` on the circle (0 to 1439). */
export const forward = (a: number, b: number): number => mod(b - a);

/** Is minute `m` inside the window `[start, end]`, which may wrap past midnight? */
export const inWindow = (m: number, start: number, end: number): boolean => forward(start, m) <= forward(start, end);

/** Bandwidth in minutes for an effective sample size. */
export function bandwidthFor(nEff: number): number {
  if (!(nEff > 0)) return RELEASE_BW_MAX;
  return Math.min(RELEASE_BW_MAX, Math.max(RELEASE_BW_MIN, RELEASE_BW_SCALE * nEff ** -0.2));
}

/** A wrapped Gaussian KDE of a 1440-bin weighted histogram, normalised to sum to 1. */
export function wrappedKde(hist: readonly number[], bw: number): number[] {
  const reach = Math.ceil(4 * bw);
  const kernel = Array.from({ length: 2 * reach + 1 }, (_, i) => Math.exp(-0.5 * ((i - reach) / bw) ** 2));
  const out = Array.from({ length: DAY_MINUTES }, () => 0);
  for (let m = 0; m < DAY_MINUTES; m++) {
    const w = hist[m] ?? 0;
    if (w === 0) continue;
    for (let k = -reach; k <= reach; k++) out[mod(m + k)]! += w * kernel[k + reach]!;
  }
  const sum = out.reduce((a, b) => a + b, 0);
  return sum > 0 ? out.map((v) => v / sum) : out;
}

/** The minutes of the `mass` highest-density region of a normalised density. */
export function hdrMask(density: readonly number[], mass: number): boolean[] {
  const order = density.map((v, i) => [v, i] as const).sort((a, b) => b[0] - a[0] || a[1] - b[1]);
  const mask = Array.from({ length: density.length }, () => false);
  let acc = 0;
  for (const [v, i] of order) {
    if (acc >= mass || v <= 0) break;
    mask[i] = true;
    acc += v;
  }
  return mask;
}

/** The mask's stretches on the circle as `[start, end]` pairs, gaps shorter than `gap` minutes closed. */
export function stretches(mask: readonly boolean[], gap: number): [number, number][] {
  const n = mask.length;
  const filled = [...mask];
  if (filled.every(Boolean)) return [[0, n - 1]];
  if (!filled.some(Boolean)) return [];
  // Close short gaps, walking the circle from a minute that is in the mask.
  const origin = filled.indexOf(true);
  let i = 0;
  while (i < n) {
    const m = (origin + i) % n;
    if (filled[m]) {
      i++;
      continue;
    }
    let len = 0;
    while (len < n && !filled[(origin + i + len) % n]) len++;
    if (len < gap) for (let k = 0; k < len; k++) filled[(origin + i + k) % n] = true;
    i += len;
  }
  if (filled.every(Boolean)) return [[0, n - 1]];
  // Start from a minute just after a gap so no stretch is split at the origin.
  const first = filled.findIndex((v, m) => v && !filled[(m - 1 + n) % n]);
  const out: [number, number][] = [];
  for (let k = 0; k < n; k++) {
    const m = (first + k) % n;
    if (!filled[m] || filled[(m - 1 + n) % n]) continue;
    let end = m;
    while (filled[(end + 1) % n] && (end + 1) % n !== m) end = (end + 1) % n;
    out.push([m, end]);
  }
  return out;
}

/** The shortest window on the circle holding at least `need` of the minute-sorted reports (minutes from `origin`). */
function shorth(points: readonly { minute: number; n: number }[], origin: number, need: number): [number, number] {
  // Expand to one entry per report, as offsets from the stretch's start (the stretch never wraps on itself).
  const offs: number[] = [];
  for (const p of points) for (let k = 0; k < p.n; k++) offs.push(forward(origin, p.minute));
  offs.sort((a, b) => a - b);
  const k = Math.max(1, Math.min(offs.length, need));
  let best: [number, number] = [offs[0]!, offs[offs.length - 1]!];
  for (let i = 0; i + k - 1 < offs.length; i++) {
    const lo = offs[i]!;
    const hi = offs[i + k - 1]!;
    if (hi - lo < best[1] - best[0]) best = [lo, hi];
  }
  return [mod(origin + best[0]), mod(origin + best[1])];
}

/** The favourite times of one result type at one school. */
export function estimateReleaseTimes(groups: readonly ReleaseGroup[]): ReleaseEstimate {
  const clean = groups.filter(
    (g) => Number.isInteger(g.minute) && g.minute >= 0 && g.minute < DAY_MINUTES && g.n > 0 && g.day !== '',
  );
  const perDay = new Map<string, number>();
  for (const g of clean) perDay.set(g.day, (perDay.get(g.day) ?? 0) + g.n);
  const reports = clean.reduce((a, g) => a + g.n, 0);
  const days = perDay.size;
  if (reports < RELEASE_MIN_REPORTS || days < RELEASE_MIN_DAYS) {
    return { reports, days, verdict: 'thin', windows: [] };
  }

  const hist = Array.from({ length: DAY_MINUTES }, () => 0);
  let sumW = 0;
  let sumW2 = 0;
  for (const g of clean) {
    const w = 1 / Math.sqrt(perDay.get(g.day)!);
    hist[g.minute]! += w * g.n;
    sumW += w * g.n;
    sumW2 += w * w * g.n;
  }
  const density = wrappedKde(hist, bandwidthFor((sumW * sumW) / sumW2));
  const mask = hdrMask(density, RELEASE_HDR_MASS);
  if (mask.filter(Boolean).length > RELEASE_MAX_SPREAD) return { reports, days, verdict: 'spread', windows: [] };

  const grown = [...mask];
  for (const [s, e] of stretches(mask, RELEASE_MERGE_GAP)) {
    let top = 0;
    for (let k = 0; k <= forward(s, e); k++) top = Math.max(top, density[mod(s + k)]!);
    const floor = top * RELEASE_EDGE_LEVEL;
    for (let k = 1; k <= RELEASE_EDGE_REACH && density[mod(s - k)]! >= floor; k++) grown[mod(s - k)] = true;
    for (let k = 1; k <= RELEASE_EDGE_REACH && density[mod(e + k)]! >= floor; k++) grown[mod(e + k)] = true;
  }

  const windows: ReleaseWindow[] = [];
  for (const [s, e] of stretches(grown, RELEASE_MERGE_GAP)) {
    const inside = clean.filter((g) => inWindow(g.minute, s, e));
    const count = inside.reduce((a, g) => a + g.n, 0);
    if (count === 0) continue;
    const [start, end] = shorth(inside, s, Math.ceil(RELEASE_CORE_MASS * count));
    const core = inside.filter((g) => inWindow(g.minute, start, end));
    const coreReports = core.reduce((a, g) => a + g.n, 0);
    const coreDays = new Set(core.map((g) => g.day)).size;
    let peak = start;
    for (let k = 0; k <= forward(start, end); k++) {
      const m = mod(start + k);
      if (density[m]! > density[peak]!) peak = m;
    }
    const share = Math.round((coreReports / reports) * 100) / 100;
    if (
      coreReports < RELEASE_WINDOW_MIN_REPORTS ||
      coreDays < RELEASE_MIN_DAYS ||
      coreReports / reports < RELEASE_MIN_WINDOW_SHARE
    ) {
      continue;
    }
    windows.push({ start, end, peak, reports: coreReports, days: coreDays, share });
  }
  windows.sort((a, b) => b.reports - a.reports || a.start - b.start);
  const kept = windows.slice(0, RELEASE_MAX_WINDOWS);
  return { reports, days, verdict: kept.length > 0 ? 'windows' : 'spread', windows: kept };
}

/**
 * The zone a school keeps its clock in, from its state. Only daylight saving matters for the estimate (every US zone
 * but Arizona's, Hawaii's and Puerto Rico's moves on the same dates, so their wall clocks keep the same habits), and
 * the page shows each time in the reader's own zone; the map still names each state's main zone so the fallback text
 * the server renders is the school's own clock.
 */
const STATE_ZONES: Record<string, string> = {
  AL: 'America/Chicago',
  AK: 'America/Anchorage',
  AZ: 'America/Phoenix',
  AR: 'America/Chicago',
  CA: 'America/Los_Angeles',
  CO: 'America/Denver',
  HI: 'Pacific/Honolulu',
  IA: 'America/Chicago',
  ID: 'America/Boise',
  IL: 'America/Chicago',
  KS: 'America/Chicago',
  LA: 'America/Chicago',
  MN: 'America/Chicago',
  MO: 'America/Chicago',
  MS: 'America/Chicago',
  MT: 'America/Denver',
  ND: 'America/Chicago',
  NE: 'America/Chicago',
  NM: 'America/Denver',
  NV: 'America/Los_Angeles',
  OK: 'America/Chicago',
  OR: 'America/Los_Angeles',
  PR: 'America/Puerto_Rico',
  SD: 'America/Chicago',
  TN: 'America/Chicago',
  TX: 'America/Chicago',
  UT: 'America/Denver',
  WA: 'America/Los_Angeles',
  WI: 'America/Chicago',
  WY: 'America/Denver',
};

export function releaseZoneOf(state: string | null | undefined, city?: string | null): string {
  // Texas Tech El Paso keeps Mountain time; the rest of Texas is Central.
  if (state === 'TX' && city?.trim().toLowerCase() === 'el paso') return 'America/Denver';
  return (state && STATE_ZONES[state.toUpperCase()]) || 'America/New_York';
}
