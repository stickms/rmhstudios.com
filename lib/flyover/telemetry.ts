/**
 * Flyover telemetry and the console note (Sprint 16, feature 23; spec 23, O-16-1, Q10; REF-N13, REF-F47, REF-E32).
 *
 * The owner shipped the flyover on by default, so the question is whether people turn it off, why it is off where it is
 * and how it runs. This module answers it through the one path the site already has, `POST /api/rum` (`lib/rum.ts`), with
 * one anonymous `FLYOVER` sample per kind of event per page view. Nothing else leaves the device.
 *
 * What a sample is, exactly (the test `lib/flyover/__tests__/telemetry.test.ts` pins the field set):
 *   name    'FLYOVER'
 *   value   the p95 of the main-thread cost of the flyover's frames over its first 10 s of activity, whole ms (0 when
 *           it was not active, or no frame ran)
 *   path    the first path segment only ('/feed', never '/feed/<id>'; `lib/rum.ts` sends the whole path for vitals)
 *   flyover { event, reason?, tier?, driver? }
 *             event   'active' | 'off' | 'fallback' | 'tier'
 *             reason  why it is off (a FlyoverOffReason) or why it fell back to the flat page
 *                     ('first-frame' | 'engine-error' | 'family-error' | 'coverage' | 'budget')
 *             tier    the quality tier, 0 to 3; driver 'scroll' | 'frame'
 * plus what every beacon carries (the trace id, the bucketed device context). No account id, handle or URL, no timing
 * finer than a millisecond, and nothing at all while Do Not Track is on (honoured though the data is anonymous).
 *
 * When, and how many:
 *   active    once, after 10 s of the flyover's activity (frames), or when the page is hidden or left, whichever is first
 *   off       once, when the flyover is off for a reason a reader or their device chose (not on a page that has none;
 *             a page off from its first paint, `html[data-flyover='off']`, never loads this module, so reduced motion
 *             and Still are seen only when they change while the flyover runs)
 *   fallback  once, when the flyover failed and the page went back to flat
 *   tier      once, when the tier moves after the `active` sample went out (before that the sample carries the tier)
 * so a page view sends one beacon, and one more when something changed. Turning the setting off is its own sample
 * (`reportSettingOff`, from the Appearance row, where the engine never loads): `off` with reason `setting`, once.
 *
 * Nothing here schedules a frame or a timer loop (P-4): it listens to the bridge's `state` event and to the engine's
 * measured frames, so a page at rest costs nothing, and 'sent at 10 s' means 'the first frame after 10 s'.
 */
import type { FlyoverStatus } from './engine';
import { onFlyover } from './bridge';
import { expCurl } from './curves';
import { readInk } from './ink';
import { sendRumSample, type RumFlyover, type RumSample } from '@/lib/rum';
import type { FlyoverOffReason, Ink, QualityTier } from './types';

/** The window the `active` sample measures, ms of the flyover's activity. */
export const ACTIVE_WINDOW_MS = 10_000;
/** Frame costs are binned to whole milliseconds and capped here (one bucket for everything slower). */
const MAX_BIN = 200;

/** The off reasons a page view reports: the reader's or their device's choice. `app-route` and `not-a-surface` are not. */
export const REPORTED_OFF: ReadonlySet<FlyoverOffReason> = new Set<FlyoverOffReason>([
  'unsupported',
  'reduced-motion',
  'still',
  'forced-colors',
  'setting',
  'page-toggle',
]);

export type TelemetryEvent = RumFlyover['event'];

export interface TelemetryDeps {
  send(sample: RumSample, attribution: { flyover: RumFlyover }): void;
  /** True when Do Not Track is on: then nothing is collected or sent. */
  dnt(): boolean;
  /** The page's first path segment as `/segment` (`/` for the home page). */
  path(): string;
  driver(): 'scroll' | 'frame';
}

export interface Telemetry {
  /** The engine's state changed (read `flyoverStatus()` and pass it in). */
  state(status: FlyoverStatus): void;
  /** One measured active frame: its cost (ms) and the tier it ran at. */
  frame(cost: number, now: number, tier: QualityTier | null): void;
  /** The page is hidden or being left: send what is pending. */
  hide(): void;
  /** The member turned the setting off (settings page). */
  settingOff(): void;
  /** The samples sent so far, as `event` or `off:reason` (for tests and the debug view). */
  sent(): readonly string[];
}

/** The p95 of a histogram of whole-millisecond costs (nearest rank); 0 when empty. */
export function histogramP95(bins: readonly number[]): number {
  let n = 0;
  for (const c of bins) n += c;
  if (n === 0) return 0;
  const rank = Math.ceil(0.95 * n);
  let seen = 0;
  for (let ms = 0; ms < bins.length; ms += 1) {
    seen += bins[ms] ?? 0;
    if (seen >= rank) return ms;
  }
  return bins.length - 1;
}

export function createTelemetry(deps: TelemetryDeps): Telemetry {
  /** `event` or `event:reason`: an `off` sample goes once per reason (the setting's own change is one of them). */
  const sentKeys = new Set<string>();
  const bins: number[] = new Array<number>(MAX_BIN + 1).fill(0);
  /** performance.now() of the first measured frame of this view, or null before one. */
  let startedAt: number | null = null;
  /** The flyover has been active in this view and its `active` sample has not gone out. */
  let pendingActive = false;
  let lastTier: QualityTier | undefined;
  let sentTier: QualityTier | undefined;
  let optedOut: boolean | null = null;

  const blocked = (): boolean => {
    if (optedOut === null) optedOut = deps.dnt();
    return optedOut;
  };

  function emit(
    event: TelemetryEvent,
    value: number,
    extra: { reason?: string; tier?: QualityTier | undefined },
  ): void {
    const key = event === 'off' ? `off:${extra.reason ?? ''}` : event;
    if (blocked() || sentKeys.has(key)) return;
    sentKeys.add(key);
    const flyover: RumFlyover = { event };
    if (extra.reason !== undefined) flyover.reason = extra.reason;
    if (extra.tier !== undefined) flyover.tier = extra.tier;
    flyover.driver = deps.driver();
    deps.send({ name: 'FLYOVER', value: Math.max(0, Math.round(value)), path: deps.path() }, { flyover });
  }

  function flushActive(): void {
    if (!pendingActive) return;
    pendingActive = false;
    sentTier = lastTier;
    emit('active', histogramP95(bins), { tier: lastTier });
  }

  return {
    state(status) {
      if (blocked()) return;
      if (status.tier !== null) lastTier = status.tier;
      const { state, reason } = status;
      if (state === 'active') {
        if (!sentKeys.has('active')) pendingActive = true;
      } else if (state === 'failed') {
        // A fallback is not a run worth a frame-time sample: drop the pending one, report why it fell back.
        pendingActive = false;
        emit('fallback', 0, { reason: status.cause ?? 'engine-error', tier: lastTier });
      } else if (state === 'off' || state === 'unsupported') {
        flushActive();
        if (reason !== null && REPORTED_OFF.has(reason)) emit('off', 0, { reason });
      }
    },

    frame(cost, now, tier) {
      if (blocked()) return;
      if (tier !== null) {
        if (sentTier !== undefined && tier !== sentTier) {
          // The tier moved after the `active` sample went out: one `tier` sample carries where it went.
          sentTier = tier;
          lastTier = tier;
          emit('tier', histogramP95(bins), { tier });
        } else lastTier = tier;
      }
      if (!pendingActive) return;
      if (startedAt === null) startedAt = now;
      const bin = Math.min(MAX_BIN, Math.max(0, Math.round(cost)));
      bins[bin] = (bins[bin] ?? 0) + 1;
      if (now - startedAt >= ACTIVE_WINDOW_MS) flushActive();
    },

    hide() {
      flushActive();
    },

    settingOff() {
      emit('off', 0, { reason: 'setting' });
    },

    sent: () => [...sentKeys],
  };
}

// ── The wiring ─────────────────────────────────────────────────────────────────────────────────────────────────────

function doNotTrack(): boolean {
  try {
    const nav = navigator as Navigator & { msDoNotTrack?: string };
    const win = window as Window & { doNotTrack?: string };
    const v = nav.doNotTrack ?? win.doNotTrack ?? nav.msDoNotTrack;
    return v === '1' || v === 'yes';
  } catch {
    return false;
  }
}

function pathLabel(): string {
  try {
    const first = window.location.pathname.split('/')[1] ?? '';
    return '/' + first.slice(0, 40);
  } catch {
    return '/';
  }
}

const liveDeps = (): TelemetryDeps => ({
  send: (sample, attribution) => sendRumSample(sample, attribution),
  dnt: doNotTrack,
  path: pathLabel,
  // The engine poses by frame today (the ScrollDriver is built and tested but the engine does not choose it yet).
  driver: () => 'frame',
});

let shared: Telemetry | null = null;
const instance = (): Telemetry => (shared ??= createTelemetry(liveDeps()));

/**
 * The member turned the setting off on `/settings/appearance` (FR-4a). Lazy-imported by the Appearance row, so the
 * settings page's own chunk does not carry this module; Do Not Track is honoured inside.
 */
export function reportSettingOff(): void {
  instance().settingOff();
}

/** What the wiring reads of the engine: injected, so this module does not import it (the settings page loads it lazily). */
export interface EngineProbe {
  status(): FlyoverStatus | null;
  tier(): QualityTier | null;
  onFrame(fn: (cost: number) => void): () => void;
}

let started = false;
let probe: EngineProbe | null = null;

/**
 * Start listening (the lazy boot chunk calls this once; a second call changes nothing). The engine need not be running
 * yet: the bridge's `state` event and the engine's frame tap are what feed it. Returns `sync`, which reads the engine's
 * status now: the engine does not raise `state` for a page that is off from its first look (reduced motion, Globe motion
 * Still, forced colours), so the caller syncs once after the engine has started.
 */
export function startTelemetry(engine: EngineProbe): () => void {
  if (started || typeof window === 'undefined') return syncNow;
  started = true;
  probe = engine;
  if (doNotTrack()) return syncNow;
  const tel = instance();
  onFlyover('state', syncNow);
  onFlyover('route', syncNow);
  engine.onFrame((cost) => tel.frame(cost, window.performance.now(), engine.tier()));
  window.addEventListener('pagehide', () => tel.hide());
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') tel.hide();
  });
  syncNow();
  return syncNow;
}

/** Reads the engine's status into the telemetry (and schedules the console note while the flyover is active). */
function syncNow(): void {
  if (!probe || shared === null) return;
  const status = probe.status();
  if (!status) return;
  shared.state(status);
  if (status.state === 'active') scheduleConsoleNote();
}

// ── The console note (FR-4) ────────────────────────────────────────────────────────────────────────────────────────

/** Once per tab: the note has been printed (sessionStorage `rmh-flyover-note`; a blocked storage prints once per load). */
export const NOTE_KEY = 'rmh-flyover-note';
const NOTE_W = 96;
const NOTE_H = 48;
const CURVE_STEPS = 24;

let noteLabels: Readonly<Record<string, string>> = {};
let noteScheduled = false;

/** Hand the note its translated words (the labels source in `components/flyover/boot.ts` calls this). */
export function setTelemetryLabels(labels: Readonly<Record<string, string>>): void {
  noteLabels = labels;
}

/** The bend curve (the exponential curl the page lies on) as an SVG path in a `NOTE_W` by `NOTE_H` box. */
export function bendPath(): string {
  const pad = 4;
  const pts: string[] = [];
  for (let i = 0; i <= CURVE_STEPS; i += 1) {
    const u = i / CURVE_STEPS;
    const x = pad + u * (NOTE_W - 2 * pad);
    const y = NOTE_H - pad - expCurl(u) * (NOTE_H - 2 * pad);
    pts.push(`${i === 0 ? 'M' : 'L'}${x.toFixed(1)} ${y.toFixed(1)}`);
  }
  return pts.join(' ');
}

/**
 * The note's image: the bend curve with a dot riding it. The dot rides with SMIL inside the image (which animates in the
 * console's own `<img>`), or sits still when `animated` is false. Colours are the page's ink, resolved by the caller.
 */
export function noteSvg(ink: Pick<Ink, 'text' | 'muted'>, animated: boolean): string {
  const path = bendPath();
  const dot = animated
    ? `<circle r="3" fill="${ink.text}"><animateMotion dur="2.4s" repeatCount="indefinite" path="${path}"/></circle>`
    : `<circle cx="${NOTE_W - 4}" cy="4" r="3" fill="${ink.text}"/>`;
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${NOTE_W}" height="${NOTE_H}" viewBox="0 0 ${NOTE_W} ${NOTE_H}">` +
    `<path d="${path}" fill="none" stroke="${ink.muted}" stroke-width="1.5"/>` +
    `${dot}</svg>`
  );
}

export const NOTE_FALLBACK =
  'This page is the Flyover. Turn it off in Settings, Appearance, or press Shift + ~ for this page.';

/**
 * Prints the note: the image, then the line. `%c` styles the first (a background image, sized to the SVG) and resets for
 * the second. Prints nothing and returns false when `console` is missing; the caller decides whether it is the first.
 */
export function printConsoleNote(
  labels: Readonly<Record<string, string>>,
  ink: Pick<Ink, 'text' | 'muted'>,
  animated: boolean,
): boolean {
  // eslint-disable-next-line no-console -- the note is the feature: a line in the console, not an app log
  if (typeof console === 'undefined' || typeof console.log !== 'function') return false;
  const svg = noteSvg(ink, animated);
  const url = `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  const line = labels['telemetry-note'] ?? NOTE_FALLBACK;
  const image = `font-size:1px;padding:${NOTE_H / 2}px ${NOTE_W / 2}px;background:url("${url}") no-repeat center / ${NOTE_W}px ${NOTE_H}px;`;
  // eslint-disable-next-line no-console -- the note is the feature: a line in the console, not an app log
  console.log(`%c %c${line}`, image, 'font-size:13px;');
  return true;
}

function noteSeen(): boolean {
  try {
    return window.sessionStorage.getItem(NOTE_KEY) === '1';
  } catch {
    return false;
  }
}

function markNoteSeen(): void {
  try {
    window.sessionStorage.setItem(NOTE_KEY, '1');
  } catch {
    /* storage blocked: the note then prints once per load (noteScheduled) */
  }
}

/** Once per tab, at idle, while the flyover is active; a page where it is off prints nothing. */
function scheduleConsoleNote(): void {
  if (noteScheduled || noteSeen()) return;
  noteScheduled = true;
  const print = (): void => {
    const state = probe?.status()?.state;
    if (state !== 'active' && state !== 'paused') {
      noteScheduled = false;
      return;
    }
    const still = document.documentElement.getAttribute('data-jelly-motion') === 'still';
    printConsoleNote(noteLabels, readInk(window, document), !still);
    markNoteSeen();
  };
  const idle = (window as Window & { requestIdleCallback?: (fn: () => void, o?: { timeout: number }) => number })
    .requestIdleCallback;
  if (typeof idle === 'function') idle.call(window, print, { timeout: 4000 });
  else window.setTimeout(print, 2000);
}
