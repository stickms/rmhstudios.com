/**
 * The flyover engine (FR-3, FR-11, FR-12, FR-14; plan §Architecture, §Engine API).
 *
 * `startFlyover()` (a singleton) resolves eligibility (03) and, when the page may fly, builds one SESSION: the style
 * saver, the layers, the plane set, the margins, the hit listeners, the observers and the one scheduler, plus the
 * drawing families for the current quality tier. A session is torn down exactly (`stop`, a setting turned off, a route
 * to a page that is not a surface, a failure): every inline style the engine wrote is put back from a saved copy, every
 * node it made is removed, every observer and listener is gone, so the DOM after teardown equals the DOM before (N10).
 *
 * States (the frozen `FlyoverState`): `loading` until the first posed frame, then `active`; `paused` while the tab is
 * hidden, the scene is off screen, the globe is open (or a dialog or the game asks); `failed` when anything breaks;
 * `off` / `unsupported` when eligibility says no. `entering` and `leaving` belong to 04; until it merges the engine goes
 * straight to `active` and back to `off`.
 *
 * Failure (REF-F08) is: no first posed frame within `FIRST_FRAME_MS`; an exception in the engine; a second exception in
 * a family (the first unmounts that family alone); a layout pass that finds the planes no longer cover the column. It
 * tears down, writes `sessionStorage['rmh-flyover-failed']`, announces it, and the installer does not load the engine
 * again in this tab.
 *
 * Frame order (P-1, never a forced layout between writes): READ (clear every engine transform, partition and measure on
 * a layout pass, queued `measure(fn)` callbacks, the viewport, the keep-outs) → COMPUTE (camera, the window) → WRITE
 * (poses, layer boxes, drawing planes) → each mounted family's `layout` / `frame`.
 */
import { emitFlyover, onFlyover } from './bridge';
import { AMBIENT_HZ, FIRST_FRAME_MS, FLYOVER_FAILED_KEY } from './constants';
import {
  readEligibilityInput,
  resolveFlyover,
  setPageOverride,
  type Eligibility,
  type EligibilityInput,
} from './eligibility';
import { BAND_SOURCES } from './band-sources';
import { FAMILIES } from './families';
import { geometry as defaultGeometry } from './geometry';
import { createHit, type Hit } from './hit';
import { readInk, inkChanged } from './ink';
import { createLayers, type Layers } from './layers';
import { createMargins, type Margins } from './margins';
import { pageToggleAllowed } from './page-toggle';
import { createPose, isEditable, type PoseController } from './pose';
import { createPlaneSet, domProbe, remeasureDelay, type PlaneSet, type Probe } from './planes';
import {
  capPlanes,
  createGovernor,
  createQuality,
  createRefine,
  MAX_POSED,
  PHONE_MAX_W,
  readDeviceFacts,
  staticTier,
  tileDpr,
  type Governor,
  type GovernorStats,
  type Quality,
  type Refine,
} from './quality';
import { createScheduler, type FrameInfo, type Scheduler } from './scheduler';
import { StyleSaver } from './styles';
import { createLayerFader, createTransition, type Transition } from './transition';
import type {
  BandSource,
  Camera,
  Channel,
  DrawingFamily,
  FamilyContext,
  FlyoverHandle,
  FlyoverOffReason,
  FlyoverState,
  Geometry,
  Ink,
  PauseReason,
  QualityTier,
  Strip,
  Viewport,
} from './types';

export interface StartOptions {
  /** The flyover's translated strings (components/flyover/labels.ts and each feature's labels file). */
  labels?: Readonly<Record<string, string>>;
  /** Test seams: the engine reads everything through these, so it runs in node on a synthetic DOM. */
  deps?: Partial<EngineDeps>;
}

export interface EngineDeps {
  win: Window;
  doc: Document;
  probe: Probe;
  geometry: Geometry;
  families: Record<string, () => Promise<{ family: DrawingFamily }>>;
  resolve(win: Window, doc: Document, override: 'on' | 'off' | null): Eligibility;
  /** 04: play the lift and the set-down (default true); false goes straight to `active` and `off`. */
  transitions: boolean;
}

/** The announcements' English, used when no label was handed in. */
const DEFAULT_LABELS: Readonly<Record<string, string>> = {
  'engine-on': 'Flyover on',
  'engine-off': 'Flyover off',
  'engine-unavailable': 'Flyover is unavailable on this page',
  'setting-announce-on': 'Flyover on for this page',
  'setting-announce-off': 'Flat page for this page',
};

/** The label keys a user-initiated change announces with: the engine's (a setting) and 03's (the page toggle). */
const ENGINE_SAID = { on: 'engine-on', off: 'engine-off' } as const;
const TOGGLE_SAID = { on: 'setting-announce-on', off: 'setting-announce-off' } as const;

type FamilyEvent = 'layout' | 'theme' | 'tier' | 'state' | 'pointer' | 'sheet-click';

/** The boxes the engine treats as chrome: the scene passes under them and nothing may be drawn into them (P-7). */
const KEEP_OUTS: ReadonlyArray<readonly [string, string]> = [
  ['sidebar', '.site-sidebar'],
  ['margin-search', '.site-margin__search'],
  ['margin-page', '.site-margin__page'],
  ['margin-rail', '.site-margin__rail'],
  // The margin's lists ("Trending", "Who to follow"): one keep-out round every group (11 review: turntable labels landed
  // over them, since only the search, the page slot and the dock were kept out).
  ['margin-lists', '.site-margin__group'],
  ['margin-dock', '.site-margin__dock'],
  ['fab-lane', '.fab-lane'],
  ['globe', '.globe-nav__dock'],
];

interface FamilyRec {
  id: string;
  family: DrawingFamily;
  mounted: boolean;
  needsLayout: boolean;
}

interface Session {
  saver: StyleSaver;
  scheduler: Scheduler;
  layers: Layers;
  planes: PlaneSet;
  margins: Margins;
  hit: Hit;
  quality: Quality;
  /** 25: the frame-time governor (steps the tier) and the canvas-tile refine. */
  gov: Governor;
  refine: Refine;
  refineTimer: number | null;
  lastScrollY: number;
  /** 25: this frame ran a layout pass (a measure, a family's `layout`): a one-off cost the governor does not count. */
  relaid: boolean;
  /** 25: the debug hook holds the tier (the browser case's tier screenshots): the governor measures nothing meanwhile. */
  govHeld: boolean;
  ro: ResizeObserver | null;
  io: IntersectionObserver | null;
  ioSeen: Map<Element, boolean>;
  observedRoot: Element | null;
  cleanups: Array<() => void>;
  timers: Set<number>;
  families: Map<string, FamilyRec>;
  loaded: Map<string, DrawingFamily>;
  events: Map<FamilyEvent, Set<{ owner: string; fn: (e?: PointerEvent | MouseEvent) => void }>>;
  shared: Map<string, unknown>;
  ink: Ink;
  vp: Viewport;
  cam: Camera;
  docHeight: number;
  layoutDirty: boolean;
  routeCheck: boolean;
  lastMeasure: number;
  measureTimer: number | null;
  firstFrameTimer: number | null;
  posedOnce: boolean;
  faults: number;
  throwNext: 'engine' | 'family' | null;
  loadToken: number;
  /** 04: the lift and set-down controller (null when transitions are off). */
  tr: Transition | null;
  /** 04: the time of the last scroll, ms (the page-load lift waits for it to settle). */
  lastScroll: number;
  /** 12: the raise sources and the typing hold. */
  pose: PoseController;
  poseTimer: number | null;
  /** What the mounted families asked for at the last `syncAmbient` (a family's `ambient` may change while mounted). */
  familiesAmbient: boolean;
  /** The families whose last frame asked for another one (the debug hook's `keepers`: who is holding the page awake). */
  keepers: string[];
}

interface Engine {
  handle: FlyoverHandle;
  pause(reason: PauseReason): void;
  resume(reason: PauseReason): void;
  setTier(tier: QualityTier): boolean;
  tier(): QualityTier | null;
  stats(): GovernorStats | null;
  status(): FlyoverStatus;
  dispose(): void;
}

let current: Engine | null = null;

/** 23: why the flyover fell back to the flat page (the telemetry's `reason`; the debug hook's `failCause` is coarser). */
export type FlyoverFailCause = 'first-frame' | 'engine-error' | 'family-error' | 'coverage' | 'budget';
export interface FlyoverStatus {
  state: FlyoverState;
  reason: FlyoverOffReason | null;
  cause: FlyoverFailCause | null;
  tier: QualityTier | null;
}

/** 23: the running engine's state, off reason, fallback cause and tier, or null when none was ever started. */
export function flyoverStatus(): FlyoverStatus | null {
  return current?.status() ?? null;
}

/** 23: listeners for each measured active frame's main-thread cost, ms (the governor's own samples). */
const frameTaps = new Set<(ms: number) => void>();
export function onFlyoverFrame(fn: (ms: number) => void): () => void {
  frameTaps.add(fn);
  return () => {
    frameTaps.delete(fn);
  };
}

/** Pauses the running flyover for `reason` (a dialog, the game); a no-op when none is running. */
export function pauseFlyover(reason: PauseReason): void {
  current?.pause(reason);
}
export function resumeFlyover(reason: PauseReason): void {
  current?.resume(reason);
}
/** 25: moves the live quality tier (never above the device's ceiling). False when nothing changed or none is running. */
export function setFlyoverTier(tier: QualityTier): boolean {
  return current?.setTier(tier) ?? false;
}
/** 25: the last frame window's numbers (and the live tier, the ceiling, a budget fallback), or null when none is running. */
export function flyoverQualityStats(): GovernorStats | null {
  return current?.stats() ?? null;
}
/** The live tier of the running flyover, or null. */
export function flyoverTier(): QualityTier | null {
  return current?.tier() ?? null;
}

export function startFlyover(opts?: StartOptions): FlyoverHandle | null {
  if (current) return current.handle;
  try {
    const win = opts?.deps?.win ?? (typeof window === 'undefined' ? null : window);
    const doc = opts?.deps?.doc ?? (typeof document === 'undefined' ? null : document);
    if (!win || !doc) return null;
    try {
      if (win.sessionStorage.getItem(FLYOVER_FAILED_KEY) === '1') return null;
    } catch {
      /* storage blocked: carry on */
    }
    const deps: EngineDeps = {
      win,
      doc,
      probe: opts?.deps?.probe ?? domProbe(win),
      geometry: opts?.deps?.geometry ?? defaultGeometry,
      families: opts?.deps?.families ?? FAMILIES,
      transitions: opts?.deps?.transitions ?? true,
      resolve:
        opts?.deps?.resolve ??
        ((w, d, ov) => {
          const input: EligibilityInput = readEligibilityInput(d, w);
          return resolveFlyover({ ...input, pageOverride: ov ?? input.pageOverride });
        }),
    };
    const engine = createEngine(deps, opts?.labels ?? {});
    current = engine;
    return engine.handle;
  } catch {
    current = null;
    return null;
  }
}

/** The box round every element a keep-out selector matches (null when none has a box): a margin's lists are several. */
function unionRect(els: ArrayLike<Element>): DOMRect | null {
  let out: DOMRect | null = null;
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (const el of Array.from(els)) {
    const r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;
    if (out === null) out = r;
    left = Math.min(left, r.left);
    top = Math.min(top, r.top);
    right = Math.max(right, r.right);
    bottom = Math.max(bottom, r.bottom);
  }
  if (out === null) return null;
  if (out.left === left && out.top === top && out.right === right && out.bottom === bottom) return out;
  const width = right - left;
  const height = bottom - top;
  const box = { x: left, y: top, left, top, right, bottom, width, height };
  return { ...box, toJSON: () => box };
}

function createEngine(deps: EngineDeps, labelsIn: Readonly<Record<string, string>>): Engine {
  const { win, doc, probe, geometry } = deps;
  const labels: Readonly<Record<string, string>> = { ...DEFAULT_LABELS, ...labelsIn };
  const stateListeners = new Set<(s: FlyoverState) => void>();
  const pauses = new Set<PauseReason>();
  const engineOffs: Array<() => void> = [];
  // One layers object for the engine's life: a closing announcement lingers in the tail across a quick restart.
  const layers = createLayers({ win, doc, saver: new StyleSaver() });

  let state: FlyoverState = 'off';
  let offReason: FlyoverOffReason | null = null;
  let override: 'on' | 'off' | null = null;
  let userInit = false;
  // What a user-initiated change announces: the engine's own words for the setting, 03's for the page toggle (FR-11).
  let said: { on: string; off: string } = ENGINE_SAID;
  let failed = false;
  /** 25: why the flyover left ('budget' when tier 0 still overran), and the last frame window's numbers. */
  let failCause: string | null = null;
  let lastStats: GovernorStats | null = null;
  let failKind: FlyoverFailCause | null = null;
  let s: Session | null = null;
  let evalTimer: number | null = null;
  let disposed = false;
  // 04: the page-load entrance is open until the engine's first look at the page; a set-down in flight remembers why.
  let entranceOpen = true;
  let leaveReason: FlyoverOffReason | null = null;
  let leaveAnnounce = false;

  // ── State ────────────────────────────────────────────────────────────────────────────────────────────────────────

  function setState(next: FlyoverState): void {
    if (state === next) return;
    state = next;
    emitFlyover('state', next);
    for (const fn of [...stateListeners]) {
      try {
        fn(next);
      } catch {
        /* a listener's fault is its own */
      }
    }
    if (s) fire('state');
  }

  const label = (key: string): string => labels[key] ?? DEFAULT_LABELS[key] ?? '';
  const isRunning = (): boolean => s !== null;

  function syncGates(): void {
    if (!s) return;
    const sch = s.scheduler;
    sch.setGate('active', !pauses.has('dialog') && !pauses.has('game'));
    sch.setGate('visible', !pauses.has('hidden'));
    sch.setGate('onScreen', !pauses.has('offscreen'));
    sch.setGate('globeClosed', !pauses.has('globe-open'));
    if (state === 'active' && pauses.size > 0) setState('paused');
    else if (state === 'entering' && pauses.size > 0) {
      // 04: a pause (hidden tab, open globe, dialog) mid-lift settles the lift at once, as one mid set-down finishes it,
      // so the scene is frozen settled under the pause and nothing jumps when it ends.
      s.tr?.settle();
      emitFlyover('transition', 1);
      setState('paused');
    } else if (state === 'leaving' && pauses.size > 0) finishSetDown();
    else if (state === 'paused' && pauses.size === 0) {
      s.layoutDirty = true;
      setState(s.tr && s.tr.phase() !== 'idle' ? (s.tr.dir() > 0 ? 'entering' : 'leaving') : 'active');
      sch.request('layout');
    }
  }

  function pause(reason: PauseReason): void {
    if (pauses.has(reason)) return;
    pauses.add(reason);
    s?.gov.reset();
    syncGates();
  }
  function resume(reason: PauseReason): void {
    if (!pauses.delete(reason)) return;
    syncGates();
  }

  // ── Eligibility and the page toggle ──────────────────────────────────────────────────────────────────────────────

  function eligibility(): Eligibility {
    if (failed) return { on: false, reason: 'failed' };
    if (!doc.querySelector('[data-flyover-surface]')) return { on: false, reason: 'not-a-surface' };
    if (doc.documentElement.classList.contains('app-route')) return { on: false, reason: 'app-route' };
    return deps.resolve(win, doc, override);
  }

  function evaluate(): void {
    if (disposed) return;
    try {
      const el = eligibility();
      const wasOn = isRunning();
      if (el.on && !wasOn) {
        activate(userInit ? 'user' : entranceOpen ? 'entrance' : 'none');
      } else if (el.on && wasOn && state === 'leaving') {
        // Turned back on mid set-down: reverse from where the page is.
        s?.tr?.reverse();
        leaveAnnounce = false;
        setState('entering');
        if (userInit) {
          userInit = false;
          s?.layers.announce(label(said.on));
        }
      } else if (!el.on && wasOn) {
        const announce = userInit;
        userInit = false;
        const animated = el.reason === 'setting' || el.reason === 'page-toggle';
        if (animated && s?.tr && (state === 'active' || state === 'entering')) {
          // 04: the page sets down (reversing the lift from where it is), then the session is torn down.
          leaveReason = el.reason;
          leaveAnnounce = announce;
          s.tr.playSetDown();
          setState('leaving');
          return;
        }
        if (animated && state === 'leaving') return;
        deactivate({ announce: announce ? said.off : null });
        offReason = el.reason;
        setState(el.reason === 'unsupported' ? 'unsupported' : 'off');
      } else if (!el.on) {
        offReason = el.reason;
        setState(el.reason === 'unsupported' ? 'unsupported' : 'off');
        userInit = false;
      }
    } catch (error) {
      fail(error);
    }
  }

  function togglePage(): void {
    // A toggle during the set-down turns it back on.
    const on = isRunning() && state !== 'leaving';
    const prev = override;
    override = on ? 'off' : 'on';
    if (!on) {
      // Under reduced motion or Globe motion Still the toggle changes nothing and says why (03 FR-11, O-16-3).
      const el = eligibility();
      if (!el.on && (el.reason === 'reduced-motion' || el.reason === 'still')) {
        override = prev;
        layers.announce(
          label(el.reason === 'reduced-motion' ? 'setting-announce-reduced-motion' : 'setting-announce-still'),
        );
        return;
      }
    }
    // The override lives in eligibility (03) too, so `readEligibilityInput` reports it; a route change clears both.
    setPageOverride(override);
    userInit = true;
    said = TOGGLE_SAID;
    evaluate();
  }

  // ── Family events ────────────────────────────────────────────────────────────────────────────────────────────────

  function fire(ev: FamilyEvent, arg?: PointerEvent | MouseEvent): void {
    const set = s?.events.get(ev);
    if (!set) return;
    for (const rec of [...set]) {
      try {
        rec.fn(arg);
      } catch (error) {
        const fam = s?.families.get(rec.owner);
        if (fam) familyFault(fam, error);
        else fail(error);
      }
    }
  }

  // ── Families ─────────────────────────────────────────────────────────────────────────────────────────────────────

  function numberFormat(n: number, unit?: 'px' | 'meter' | 'degree'): string {
    const lang = doc.documentElement.lang || undefined;
    try {
      if (unit === 'meter' || unit === 'degree') {
        return new Intl.NumberFormat(lang, {
          style: 'unit',
          unit,
          unitDisplay: 'short',
          maximumFractionDigits: 1,
        }).format(n);
      }
      const plain = new Intl.NumberFormat(lang, { maximumFractionDigits: 1 }).format(n);
      return unit === 'px' ? `${plain} px` : plain;
    } catch {
      return String(n);
    }
  }

  function makeContext(sess: Session, id: string): FamilyContext {
    const on = (ev: FamilyEvent, fn: (e?: PointerEvent | MouseEvent) => void): (() => void) => {
      let set = sess.events.get(ev);
      if (!set) sess.events.set(ev, (set = new Set()));
      const rec = { owner: id, fn };
      set.add(rec);
      return () => {
        set.delete(rec);
      };
    };
    return {
      plane: (spec) => sess.layers.plane(spec, id),
      margins: { reserve: (req) => sess.margins.reserve(id, req) },
      hit: { add: (region) => sess.hit.add(id, region) },
      keepOut: { add: (kid, rect) => sess.margins.addKeepOut(id, kid, rect) },
      request: (ch: Channel) => sess.scheduler.request(ch),
      labels,
      format: { number: numberFormat },
      on: on as unknown as FamilyContext['on'],
      share: (key, value) => {
        sess.shared.set(key, value);
      },
      read: <T>(key: string): T | undefined => sess.shared.get(key) as T | undefined,
      state: () => state,
      measure: (fn) => {
        sess.planes.queue(fn);
        sess.scheduler.request('layout');
      },
      child: (el, parent) => sess.planes.child(el, parent),
    };
  }

  function unmountFamily(sess: Session, rec: FamilyRec): void {
    if (rec.mounted) {
      rec.mounted = false;
      try {
        rec.family.unmount();
      } catch {
        /* unmounting must finish: the owner's nodes are removed below regardless */
      }
    }
    for (const set of sess.events.values()) for (const e of [...set]) if (e.owner === rec.id) set.delete(e);
    sess.layers.removeOwner(rec.id);
    sess.margins.releaseOwner(rec.id);
    sess.hit.removeOwner(rec.id);
    syncAmbient(sess);
  }

  function familyFault(rec: FamilyRec, error: unknown): void {
    if (!s) return;
    s.faults += 1;
    if (s.faults >= 2) {
      failKind = 'family-error';
      fail(error);
      return;
    }
    unmountFamily(s, rec);
    s.families.delete(rec.id);
  }

  function mountFamily(sess: Session, id: string, family: DrawingFamily): void {
    if (sess.families.has(id)) return;
    const rec: FamilyRec = { id, family, mounted: false, needsLayout: true };
    sess.families.set(id, rec);
    try {
      family.mount(makeContext(sess, id));
      rec.mounted = true;
    } catch (error) {
      familyFault(rec, error);
      return;
    }
    syncAmbient(sess);
    sess.layoutDirty = true;
    sess.scheduler.request('layout');
  }

  function syncFamilies(sess: Session): void {
    const tier = sess.quality.tier();
    for (const rec of [...sess.families.values()]) {
      if (rec.family.minTier > tier) {
        unmountFamily(sess, rec);
        sess.families.delete(rec.id);
      }
    }
    for (const [id, family] of sess.loaded) {
      if (family.minTier <= tier && !sess.families.has(id)) mountFamily(sess, id, family);
    }
    syncAmbient(sess);
  }

  function familiesWantAmbient(sess: Session): boolean {
    for (const rec of sess.families.values()) if (rec.mounted && rec.family.ambient === true) return true;
    return false;
  }

  function syncAmbient(sess: Session): void {
    let wanted = familiesWantAmbient(sess);
    sess.familiesAmbient = wanted;
    // 12: ambient motion is suspended while a box is typed in and while the page is pinch-zoomed.
    if (sess.pose.typing() || sess.pose.pinched()) wanted = false;
    const tier = sess.quality.tier();
    sess.scheduler.setAmbient({
      wanted,
      tierAllows: tier >= 1,
      hz: sess.vp.coarse || tier <= 1 ? AMBIENT_HZ.coarse : AMBIENT_HZ.fine,
    });
  }

  function loadFamilies(sess: Session): void {
    const token = sess.loadToken;
    for (const [id, load] of Object.entries(deps.families)) {
      void load().then(
        (mod) => {
          if (s !== sess || sess.loadToken !== token) return;
          sess.loaded.set(id, mod.family);
          if (mod.family.minTier <= sess.quality.tier()) mountFamily(sess, id, mod.family);
        },
        () => {
          /* a family that fails to load is skipped; the rest still fly */
        },
      );
    }
  }

  // ── Reading the page ─────────────────────────────────────────────────────────────────────────────────────────────

  function readViewport(prev: Viewport | null): Viewport {
    const w = doc.documentElement.clientWidth || win.innerWidth;
    let rtl = doc.documentElement.dir === 'rtl';
    if (!rtl && doc.documentElement.dir === '') {
      try {
        rtl = win.getComputedStyle(doc.documentElement).direction === 'rtl';
      } catch {
        rtl = false;
      }
    }
    return {
      w,
      h: win.innerHeight,
      dpr: win.devicePixelRatio || 1,
      scrollY: win.scrollY,
      coarse: prev ? prev.coarse : readDeviceFacts(win).coarse,
      rtl,
      phone: w < PHONE_MAX_W,
    };
  }

  function column(): HTMLElement | null {
    const main = doc.getElementById('main-content');
    if (!main) return null;
    return (main.querySelector("[data-slot='site-main-column']") as HTMLElement | null) ?? main;
  }

  function surfaceKind(): string | null {
    return doc.querySelector('[data-flyover-surface]')?.getAttribute('data-flyover-surface') ?? null;
  }

  function observe(sess: Session): void {
    if (!sess.ro) return;
    const root = doc.querySelector('[data-flyover-surface]');
    if (root === sess.observedRoot) return;
    sess.ro.disconnect();
    sess.observedRoot = root;
    if (root) sess.ro.observe(root);
    const main = doc.getElementById('main-content');
    if (main) sess.ro.observe(main);
    if (sess.io) {
      sess.io.disconnect();
      // What the old targets last said no longer counts: the new ones report on observation.
      sess.ioSeen.clear();
      const floor = sess.layers.layer('floor');
      if (floor) sess.io.observe(floor);
      if (root) sess.io.observe(root);
    }
  }

  // ── Layout passes ────────────────────────────────────────────────────────────────────────────────────────────────

  function invalidateLayout(urgent = false): void {
    if (!s) return;
    s.layoutDirty = true;
    const delay = urgent ? 0 : remeasureDelay(win.performance.now(), s.lastMeasure);
    if (delay <= 0) s.scheduler.request('layout');
    else if (s.measureTimer === null) {
      const sess = s;
      const id = win.setTimeout(() => {
        sess.timers.delete(id);
        sess.measureTimer = null;
        sess.scheduler.request('layout');
      }, delay);
      sess.timers.add(id);
      sess.measureTimer = id;
    }
  }

  // ── The frame ────────────────────────────────────────────────────────────────────────────────────────────────────

  /**
   * 25: every frame's main-thread cost feeds the governor (the callback's start to the end of the family loop). The
   * lift, the set-down and the first frame are the engine's own heavy frames, not the page's, so they do not count; nor
   * does a frame that ran a layout pass (a re-measure, a family mounted by a tier change or by its module arriving): that
   * is a one-off cost, and counting it made every tier change pay for the next drop.
   */
  function onFrame(info: FrameInfo): boolean {
    const sess = s;
    const t0 = win.performance.now();
    const settled = !!sess && sess.posedOnce && (!sess.tr || sess.tr.phase() === 'idle');
    if (sess) sess.relaid = false;
    const keep = frameBody(info);
    if (sess && s === sess && settled && !sess.relaid && !sess.govHeld) {
      const cost = win.performance.now() - t0;
      sess.gov.frame(cost);
      // An observer (the telemetry, the debug panel) never fails the flyover; no copy per frame (a Set iterates safely
      // while a tap removes itself).
      for (const tap of frameTaps) {
        try {
          tap(cost);
        } catch {
          /* an observer's fault is its own */
        }
      }
    }
    return keep;
  }

  function frameBody(info: FrameInfo): boolean {
    const sess = s;
    if (!sess) return false;
    if (sess.throwNext === 'engine') {
      sess.throwNext = null;
      throw new Error('flyover: forced engine fault');
    }

    // READ ------------------------------------------------------------------------------------------------------------
    if (sess.routeCheck) {
      sess.routeCheck = false;
      const el = eligibility();
      if (!el.on) {
        deactivate({ announce: null });
        offReason = el.reason;
        setState(el.reason === 'unsupported' ? 'unsupported' : 'off');
        return false;
      }
      observe(sess);
      sess.layoutDirty = true;
    }
    const vp = readViewport(sess.vp);
    const viewportChanged =
      vp.w !== sess.vp.w || vp.h !== sess.vp.h || vp.dpr !== sess.vp.dpr || vp.rtl !== sess.vp.rtl;
    sess.vp = vp;
    // 04: the lift and the set-down feed the camera its progress, rise and fade; settled, it is progress 1.
    const stepped = sess.tr ? sess.tr.step(info.now) : null;
    sess.cam = sess.tr ? sess.tr.camera(geometry, vp) : geometry.camera(vp, 1);
    const first = !sess.posedOnce;
    const full = sess.layoutDirty && (first || remeasureDelay(info.now, sess.lastMeasure) <= 0 || viewportChanged);
    if (full) {
      sess.relaid = true;
      sess.layoutDirty = false;
      sess.lastMeasure = info.now;
      observe(sess);
      sess.planes.measure(vp);
      const shell = sess.layers.host()?.parentElement;
      const bottom = shell ? shell.getBoundingClientRect().bottom + vp.scrollY : 0;
      sess.docHeight = Math.max(Math.ceil(bottom), vp.h);
      sess.margins.refresh(vp, sess.planes.strip, sess.cam);
      if (!sess.planes.coverage) throw new Error('flyover: the planes no longer cover the main column');
    } else if (sess.planes.hasQueued()) {
      sess.planes.runQueued();
    } else if (sess.layoutDirty && sess.measureTimer === null) {
      invalidateLayout();
    }

    // COMPUTE ---------------------------------------------------------------------------------------------------------
    // 25: a tier keeps at most so many posed planes (the nearest to the viewport's centre).
    const visible = capPlanes(sess.planes.inWindow(vp), vp.scrollY, vp.h, MAX_POSED[sess.quality.tier()]);
    watchRefine(sess, vp, info);
    // 12: the focused row is posed even outside the window (a key moved focus to it before the scroll landed).
    const pinnedRow = sess.pose.pinnedPlane(sess.planes.planes);
    if (pinnedRow && !visible.includes(pinnedRow)) visible.push(pinnedRow);
    // 12: the raise sources write each plane's raise; the typing hold keeps the camera's focus row on the box.
    const wasTyping = sess.pose.typing();
    const raised = sess.pose.step(info.now, vp, sess.planes.planes);
    // A hold that ended inside the step (its box gone past the grace) hands ambient motion back.
    if (sess.pose.typing() !== wasTyping) syncAmbient(sess);
    const holdY = sess.cam.progress >= 1 ? sess.pose.focusFor(sess.cam.focusY, info.now) : null;
    if (holdY !== null) sess.cam = { ...sess.cam, focusY: holdY };
    // The dwell (or the typing grace) is the only timer: a pointer that left, or a dwell that ended, leaves none pending.
    if (raised.wakeIn === null && sess.poseTimer !== null) {
      win.clearTimeout(sess.poseTimer);
      sess.timers.delete(sess.poseTimer);
      sess.poseTimer = null;
    }
    if (raised.wakeIn !== null && sess.poseTimer === null) {
      const id = win.setTimeout(() => {
        sess.timers.delete(id);
        sess.poseTimer = null;
        sess.scheduler.request('pointer');
      }, raised.wakeIn);
      sess.timers.add(id);
      sess.poseTimer = id;
    }

    // WRITE -----------------------------------------------------------------------------------------------------------
    // 12: the typing row is posed at the height it had when typing began, so its top edge stays put as the box grows.
    const frozen = sess.pose.frozen();
    const realRect = frozen ? frozen.plane.rect : null;
    if (frozen) frozen.plane.rect = frozen.rect;
    sess.planes.pose(visible, geometry, sess.cam, vp);
    if (frozen && realRect) frozen.plane.rect = realRect;
    sess.layers.layout(vp, sess.docHeight);
    sess.layers.pose(geometry, sess.cam, vp);

    // FAMILIES --------------------------------------------------------------------------------------------------------
    const strip: Strip = sess.planes.strip;
    const fctx = {
      now: info.now,
      dt: info.dt,
      time: info.time,
      vp,
      cam: sess.cam,
      geometry,
      strip,
      planes: visible,
      bands: sess.planes.bands,
      ink: sess.ink,
      tier: sess.quality.tier(),
      ambient: info.ambient,
    };
    let keep = false;
    sess.keepers = [];
    for (const rec of [...sess.families.values()]) {
      if (!rec.mounted) continue;
      try {
        if (sess.throwNext === 'family') {
          sess.throwNext = null;
          throw new Error(`flyover: forced fault in ${rec.id}`);
        }
        if (full || rec.needsLayout) {
          sess.relaid = true;
          rec.needsLayout = false;
          rec.family.layout?.(fctx);
        }
        if (rec.family.frame(fctx)) {
          keep = true;
          sess.keepers.push(rec.id);
        }
      } catch (error) {
        familyFault(rec, error);
        if (!s) return false;
      }
    }
    if (full) fire('layout');
    if (stepped?.active || raised.active) keep = true;
    // A family's `ambient` is read again after it ran: one that needs the ambient clock only while it draws something
    // (11's turntables) hands the need back when it has nothing, so a page without one has nothing pending at rest.
    if (familiesWantAmbient(sess) !== sess.familiesAmbient) syncAmbient(sess);

    if (first) {
      sess.posedOnce = true;
      if (sess.firstFrameTimer !== null) {
        win.clearTimeout(sess.firstFrameTimer);
        sess.timers.delete(sess.firstFrameTimer);
        sess.firstFrameTimer = null;
      }
      if (state === 'loading') {
        const moving = sess.tr !== null && sess.tr.phase() !== 'idle';
        setState(pauses.size > 0 ? 'paused' : moving ? 'entering' : 'active');
        if (!moving) emitFlyover('transition', 1);
        if (userInit) {
          userInit = false;
          sess.layers.announce(label(said.on));
        }
      }
    }
    if (sess.tr && sess.tr.phase() !== 'idle') emitFlyover('transition', sess.cam.progress);
    if (stepped?.done === 'lift') {
      if (state === 'entering') setState('active');
      emitFlyover('transition', 1);
    } else if (stepped?.done === 'down') {
      finishSetDown();
      return false;
    }
    return keep;
  }

  /**
   * 25 (REF-N03): canvas tiles are drawn at 1x while the camera moves fast and redrawn at full resolution 150 ms after it
   * stops. Only when a family has asked for the scale (`ctx.read('quality').tileDpr()`), so a page without canvas tiles
   * schedules nothing. The one timer exists only while moving.
   */
  function watchRefine(sess: Session, vp: Viewport, info: FrameInfo): void {
    const dt = info.dt > 0 ? info.dt : 0;
    const speed = Number.isFinite(sess.lastScrollY) && dt > 0 ? Math.abs(vp.scrollY - sess.lastScrollY) / dt : 0;
    sess.lastScrollY = vp.scrollY;
    if (!sess.refine.used()) return;
    if (sess.refine.step(info.now, speed)) {
      fire('layout');
      sess.scheduler.request('layout');
    }
    const wake = sess.refine.wakeIn(info.now);
    if (sess.refineTimer !== null) {
      win.clearTimeout(sess.refineTimer);
      sess.timers.delete(sess.refineTimer);
      sess.refineTimer = null;
    }
    if (wake !== null) {
      const id = win.setTimeout(() => {
        sess.timers.delete(id);
        sess.refineTimer = null;
        sess.lastScrollY = Number.NaN;
        sess.scheduler.request('scroll');
      }, wake + 1);
      sess.timers.add(id);
      sess.refineTimer = id;
    }
  }

  /** 25: long animation frames (where the API exists) count toward a tier drop; no timer, no frame, nothing at rest. */
  function observeLongFrames(sess: Session): void {
    try {
      const Obs = (win as Window & typeof globalThis).PerformanceObserver;
      if (typeof Obs !== 'function' || !Obs.supportedEntryTypes?.includes('long-animation-frame')) return;
      const po = new Obs((list) => {
        if (s !== sess || !sess.posedOnce || sess.govHeld) return;
        for (const e of list.getEntries()) {
          // The style, layout and paint at the end of the frame: what the flyover's poses cost beyond its own callback.
          const sl = (e as PerformanceEntry & { styleAndLayoutStart?: number }).styleAndLayoutStart;
          const render = typeof sl === 'number' && sl > 0 ? e.startTime + e.duration - sl : undefined;
          sess.gov.longFrame(e.duration, e.startTime, render);
        }
      });
      po.observe({ type: 'long-animation-frame', buffered: false });
      sess.cleanups.push(() => po.disconnect());
    } catch {
      /* the API is an extra signal, never required */
    }
  }

  /** 04: the set-down reached the flat page: tear the session down, announce, go `off`. */
  function finishSetDown(): void {
    const sess = s;
    if (!sess) return;
    const announce = leaveAnnounce;
    const reason = leaveReason;
    deactivate({ announce: announce ? said.off : null });
    offReason = reason;
    setState('off');
  }

  // ── Activation ───────────────────────────────────────────────────────────────────────────────────────────────────

  function activate(mode: 'user' | 'entrance' | 'none'): void {
    const saver = new StyleSaver();
    if (!layers.activate()) {
      // No shell markers (a page without the Steel shell): nothing to host a scene.
      offReason = 'not-a-surface';
      setState('off');
      return;
    }
    setState('loading');
    offReason = null;
    lastStats = null;
    const quality = createQuality(staticTier(readDeviceFacts(win)));
    const margins = createMargins({ geometry: () => geometry });
    const sess: Session = {
      saver,
      scheduler: undefined as unknown as Scheduler,
      layers,
      planes: undefined as unknown as PlaneSet,
      margins,
      hit: undefined as unknown as Hit,
      quality,
      gov: createGovernor({
        quality,
        now: () => win.performance.now(),
        onFallback: () => {
          failCause = 'budget';
          fail(new Error('flyover: tier 0 still overruns the frame budget'));
        },
      }),
      refine: createRefine(),
      refineTimer: null,
      lastScrollY: Number.NaN,
      relaid: false,
      govHeld: false,
      ro: null,
      io: null,
      ioSeen: new Map(),
      observedRoot: null,
      cleanups: [],
      timers: new Set(),
      families: new Map(),
      loaded: new Map(),
      events: new Map(),
      shared: new Map(),
      ink: readInk(win, doc),
      vp: { w: 0, h: 0, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false },
      cam: geometry.camera({ w: 1, h: 1, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false }, 1),
      docHeight: 0,
      layoutDirty: true,
      routeCheck: false,
      lastMeasure: Number.NEGATIVE_INFINITY,
      measureTimer: null,
      firstFrameTimer: null,
      posedOnce: false,
      faults: 0,
      throwNext: null,
      loadToken: 1,
      tr: null,
      lastScroll: Number.NEGATIVE_INFINITY,
      pose: createPose({ planeOf: (el) => sess.planes.planeOf(el) }),
      poseTimer: null,
      familiesAmbient: false,
      keepers: [],
    };
    s = sess;
    sess.vp = readViewport(null);
    sess.cam = geometry.camera(sess.vp, 1);
    // 25: families read the canvas-tile resolution (and the tier's plane cap) through the shared 'quality' entry.
    sess.shared.set('quality', {
      tileDpr: (): number => {
        sess.refine.markUsed();
        return tileDpr(sess.vp.dpr, sess.refine.moving());
      },
      maxPlanes: (): number => MAX_POSED[sess.quality.tier()],
    });
    observeLongFrames(sess);
    sess.scheduler = createScheduler({ win, onFrame, onError: (error) => fail(error) });
    if (deps.transitions) {
      sess.tr = createTransition({
        now: () => win.performance.now(),
        request: () => sess.scheduler.request('transition'),
        lastScroll: () => sess.lastScroll,
        fader: createLayerFader(() =>
          (['floor', 'under', 'margin', 'over'] as const).flatMap((id) => {
            const el = layers.layer(id);
            return el ? [el] : [];
          }),
        ),
      });
    }
    sess.planes = createPlaneSet({
      win,
      doc,
      saver,
      probe,
      column,
      bandSource: () => {
        const kind = surfaceKind();
        return kind ? (BAND_SOURCES as Partial<Record<string, BandSource>>)[kind] : undefined;
      },
      onError: (error) => fail(error),
    });
    sess.hit = createHit({
      win,
      doc,
      saver,
      planeKindAt: (target) => sess.planes.planeOf(target)?.kind ?? null,
      onPointer: (e) => fire('pointer', e),
      onSheetClick: (e) => fire('sheet-click', e),
    });

    for (const [id, selector] of KEEP_OUTS) {
      sess.margins.addKeepOut('engine', id, () => unionRect(doc.querySelectorAll(selector)));
    }

    const guard = (fn: () => void) => (): void => {
      try {
        fn();
      } catch (error) {
        fail(error);
      }
    };
    const listen = (target: EventTarget, type: string, fn: () => void): void => {
      const wrapped = guard(fn);
      target.addEventListener(type, wrapped);
      sess.cleanups.push(() => target.removeEventListener(type, wrapped));
    };
    listen(win, 'resize', () => invalidateLayout());
    listen(win, 'scroll', () => {
      sess.lastScroll = win.performance.now();
    });
    wirePose(sess, guard);
    listen(doc, 'visibilitychange', () => (doc.visibilityState === 'hidden' ? pause('hidden') : resume('hidden')));
    sess.cleanups.push(
      onFlyover(
        'theme',
        guard(() => {
          const next = readInk(win, doc);
          if (inkChanged(next, sess.ink)) {
            sess.ink = next;
            fire('theme');
            sess.scheduler.request('layout');
          }
        }),
      ),
      onFlyover('globe', (open) => (open === true ? pause('globe-open') : resume('globe-open'))),
      onFlyover(
        'invalidate',
        guard(() => invalidateLayout()),
      ),
    );

    // The flyover's only observers: one ResizeObserver and one IntersectionObserver (P-3, B3).
    const globals = win as Window & typeof globalThis;
    if (typeof globals.ResizeObserver === 'function') {
      sess.ro = new globals.ResizeObserver(guard(() => invalidateLayout()));
    }
    if (typeof globals.IntersectionObserver === 'function') {
      sess.io = new globals.IntersectionObserver((entries) => {
        // A surface root that left the document (the page replaced it, as a remount does) reports "not intersecting".
        // While paused no frame runs to find its replacement, so look for it here: observe() follows the new root and
        // its first report decides. Until it comes, the pause stands.
        if (entries.some((e) => !doc.documentElement.contains(e.target))) {
          observe(sess);
          return;
        }
        // The host's floor layer spans the document and the surface root spans the list: the scene is on screen while
        // either is in the viewport.
        for (const e of entries) sess.ioSeen.set(e.target, e.isIntersecting);
        let any = false;
        for (const v of sess.ioSeen.values()) any = any || v;
        if (sess.ioSeen.size > 0) (any ? resume : pause)('offscreen');
      });
    }

    // 25 moves the live tier at run time: families above it unmount, those at or below it mount.
    sess.cleanups.push(
      quality.on(() => {
        // 25: what was measured at the old tier says nothing about the new one (a hand-set tier included).
        sess.gov.reset();
        fire('tier');
        syncFamilies(sess);
        sess.layoutDirty = true;
        sess.scheduler.request('layout');
      }),
    );

    if (doc.visibilityState === 'hidden') pauses.add('hidden');
    syncGates();
    syncAmbient(sess);
    installDebug(sess);

    const arm = (): void => {
      const id = win.setTimeout(() => {
        sess.timers.delete(id);
        sess.firstFrameTimer = null;
        if (s !== sess || sess.posedOnce) return;
        // A hidden tab runs no frames: wait for it rather than call that a failure.
        if (pauses.size > 0) arm();
        else fail(new Error('flyover: no first posed frame'));
      }, FIRST_FRAME_MS);
      sess.timers.add(id);
      sess.firstFrameTimer = id;
    };
    arm();

    // 04: the lift. The page-load entrance waits for a quiet scroll; the reader's own switch does not; a route-driven
    // start (and a set-down's reverse) is settled at once (M8).
    if (sess.tr && mode !== 'none') sess.tr.playLift({ waitForScroll: mode === 'entrance' });
    sess.scheduler.start();
    // Arriving on the page is engagement: ambient motion has its idle timeout from here.
    sess.scheduler.noteInput();
    sess.scheduler.request('layout');
    loadFamilies(sess);
  }

  // ── Raise sources and typing (12) ────────────────────────────────────────────────────────────────────────────────

  /** Passive listeners that feed the pose controller: hover dwell, focus and typing, pinch zoom. No observer, no timer loop. */
  function wirePose(sess: Session, guard: (fn: () => void) => () => void): void {
    const inMain = (t: EventTarget | null): t is Element => {
      try {
        const main = doc.getElementById('main-content');
        return !!main && !!t && main.contains(t as Node);
      } catch {
        return false;
      }
    };
    const on = (target: EventTarget, type: string, fn: (e: Event) => void): void => {
      const wrapped = (e: Event): void => guard(() => fn(e))();
      target.addEventListener(type, wrapped, { capture: true, passive: true });
      sess.cleanups.push(() => target.removeEventListener(type, wrapped, { capture: true }));
    };
    const poke = (): void => sess.scheduler.request('pointer');
    // A raised row moves under a pointer that has not, and the browser then reports the pointer over the row beside it
    // (a synthetic pointerover at the same position); taking it as a new dwell makes two rows raise and settle forever.
    // A pointerover counts only where the pointer has moved since the last one that did.
    let seen: { x: number; y: number } | null = null;
    // Scrolling under a still pointer is a new row under it: that one counts.
    on(win, 'scroll', () => {
      seen = null;
    });
    on(doc, 'pointerover', (e) => {
      const pe = e as PointerEvent;
      const fine = !sess.vp.coarse && pe.pointerType !== 'touch';
      if (seen !== null && Math.hypot(pe.clientX - seen.x, pe.clientY - seen.y) < 2) return;
      seen = { x: pe.clientX, y: pe.clientY };
      sess.pose.pointerOver(inMain(pe.target) ? pe.target : null, fine, win.performance.now());
      poke();
    });
    on(doc, 'pointerout', (e) => {
      const to = (e as PointerEvent).relatedTarget;
      // Leaving the page or moving onto chrome ends the dwell; moving within the column is the next pointerover's.
      if (!inMain(to)) {
        sess.pose.pointerOut();
        poke();
      }
    });
    on(doc, 'focusin', (e) => {
      const target = e.target;
      if (!inMain(target)) return;
      let editable: boolean;
      try {
        editable = isEditable(target);
      } catch {
        editable = false;
      }
      let visible = editable;
      if (!editable) {
        try {
          visible = target.matches(':focus-visible');
        } catch {
          visible = true;
        }
      }
      sess.pose.focusIn(target, { editable, visible }, win.performance.now());
      // A focused row that is not a plane yet (a windowed list mounting it) is found by the next measure.
      if (!sess.planes.planeOf(target)) invalidateLayout(true);
      syncAmbient(sess);
      poke();
    });
    on(doc, 'focusout', () => {
      sess.pose.focusOut(win.performance.now());
      syncAmbient(sess);
      poke();
    });
    // Pinch zoom is left to the browser: hold the scene as it is (no hover raise, no ambient) until the scale is 1 again.
    const vv = win.visualViewport;
    if (vv) {
      const onZoom = guard(() => {
        const pinched = vv.scale > 1.01;
        if (pinched === sess.pose.pinched()) return;
        sess.pose.setPinched(pinched);
        syncAmbient(sess);
        poke();
      });
      vv.addEventListener('resize', onZoom);
      sess.cleanups.push(() => vv.removeEventListener('resize', onZoom));
      // A page that is already magnified when the flyover starts holds still from the start.
      onZoom();
    }
  }

  // ── Teardown ─────────────────────────────────────────────────────────────────────────────────────────────────────

  function deactivate(opts: { announce: string | null }): void {
    const sess = s;
    if (!sess) return;
    s = null;
    sess.loadToken += 1;
    sess.scheduler.dispose();
    sess.pose.reset();
    for (const rec of [...sess.families.values()]) {
      if (rec.mounted) {
        rec.mounted = false;
        try {
          rec.family.unmount();
        } catch {
          /* teardown must finish */
        }
      }
    }
    sess.families.clear();
    for (const id of sess.timers) win.clearTimeout(id);
    sess.timers.clear();
    sess.ro?.disconnect();
    sess.io?.disconnect();
    for (const cleanup of sess.cleanups.splice(0)) cleanup();
    sess.hit.dispose();
    sess.planes.releaseAll();
    sess.layers.deactivate(opts.announce !== null);
    sess.saver.restoreAll();
    sess.tr?.dispose();
    leaveAnnounce = false;
    leaveReason = null;
    removeDebug();
    pauses.clear();
    emitFlyover('transition', 0);
    if (opts.announce !== null) sess.layers.announce(label(opts.announce));
  }

  function fail(error: unknown): void {
    if (state === 'failed' || disposed) return;
    if (failCause === null) failCause = 'error';
    if (failKind === null) failKind = classifyFailure(error, failCause);
    lastStats = s?.gov.stats() ?? null;
    try {
      deactivate({ announce: 'engine-unavailable' });
    } catch {
      /* the flat page is what matters */
    }
    failed = true;
    offReason = 'failed';
    try {
      win.sessionStorage.setItem(FLYOVER_FAILED_KEY, '1');
    } catch {
      /* storage blocked: the flag is this engine's only */
    }
    setState('failed');
  }

  // ── The debug hook (FR-14) ───────────────────────────────────────────────────────────────────────────────────────

  function classifyFailure(error: unknown, cause: string): FlyoverFailCause {
    if (cause === 'budget') return 'budget';
    const message = error instanceof Error ? error.message : '';
    if (message.includes('no first posed frame')) return 'first-frame';
    if (message.includes('no longer cover')) return 'coverage';
    return 'engine-error';
  }

  function installDebug(sess: Session): void {
    if (!/[?&]flyover-debug(?:[=&]|$)/.test(win.location.search)) return;
    const hook = Object.freeze({
      get state() {
        return state;
      },
      get reason() {
        return offReason;
      },
      get tier() {
        return sess.quality.tier();
      },
      /** 25: moves the live tier like the governor does (the browser case's tier screenshots); false when unchanged. */
      setTier: (tier: QualityTier): boolean => sess.quality.setTier(tier),
      /** 25: sets the tier and keeps the governor off it until `holdTier(null)` (a screenshot of a named tier). */
      holdTier: (tier: QualityTier | null): void => {
        sess.govHeld = tier !== null;
        if (tier !== null) sess.quality.setTier(tier);
      },
      /** 25: the frame window's numbers, the ceiling, the fallback cause. */
      get quality() {
        return { ...sess.gov.stats(), failCause };
      },

      get planeCount() {
        return sess.planes.planes.length;
      },
      get pending() {
        return sess.scheduler.pending();
      },
      get pauses() {
        return [...pauses];
      },
      get reports() {
        return sess.planes.paints.map((p) => ({ tag: p.el.tagName, reasons: p.reasons }));
      },
      setAmbientIdleMs: (ms: number): void => sess.scheduler.setAmbientIdleMs(ms),
      /** The families whose last frame asked for another (empty at rest). */
      get keepers() {
        return [...sess.keepers];
      },
      /** 23: the mounted families' ids. */
      get families() {
        return [...sess.families.values()].filter((f) => f.mounted).map((f) => f.id);
      },
      /**
       * 23: the planes' boxes (as painted, viewport px) and the margin reservations (viewport px, granted or not), read
       * on demand by the debug panel; nothing is kept between calls.
       */
      get outlines() {
        const scrollY = sess.vp.scrollY;
        return {
          planes: sess.planes.planes.map((p) => {
            const r = p.el.getBoundingClientRect();
            return { kind: p.kind, x: r.left, y: r.top, w: r.width, h: r.height };
          }),
          margins: sess.margins.list().map((m) => ({
            family: m.family,
            side: m.side,
            granted: m.granted,
            x: m.rect.x,
            y: m.rect.y - scrollY,
            w: m.rect.w,
            h: m.rect.h,
          })),
        };
      },
      /** 12: the planes that face the reader now (their element, kind and raise) and the typing hold's focus row. */
      get raised() {
        return sess.planes.planes
          .filter((p) => p.pose.raise > 0)
          .map((p) => ({ el: p.el, kind: p.kind, raise: p.pose.raise }));
      },
      get holdY() {
        return sess.pose.focusFor(sess.cam.focusY, win.performance.now());
      },
      get typing() {
        return sess.pose.typing();
      },
      /** 12: whether the dwell timer is pending (none at rest). */
      get poseTimer() {
        return sess.poseTimer !== null;
      },
      setRaise: (index: number, raise: number): void => {
        const plane = sess.planes.planes[index];
        if (plane) {
          plane.pose.raise = raise;
          sess.scheduler.request('scroll');
        }
      },
      /** The page toggle, for the rest probe (testing/e2e/steel-rest.mjs): turn this page's flyover off. */
      turnOff: (): void => {
        override = 'off';
        userInit = false;
        evaluate();
      },
      /** 04: hold the lift (`dir` 'lift') or the set-down ('down') at `t`; `null` releases and carries on lifting. */
      seek: (t: number | null, dir: 'lift' | 'down' = 'lift'): void => {
        if (!sess.tr) return;
        sess.tr.seek(t, dir);
        if (state === 'loading' || state === 'paused') return;
        const phase = sess.tr.phase();
        setState(phase === 'idle' ? 'active' : phase === 'held' && dir === 'down' ? 'leaving' : 'entering');
      },
      forceFault: (kind: 'engine' | 'family'): void => {
        sess.throwNext = kind;
        sess.scheduler.request('scroll');
      },
    });
    Object.defineProperty(win, '__flyover', { value: hook, configurable: true, enumerable: false, writable: false });
  }

  function removeDebug(): void {
    try {
      delete (win as unknown as Record<string, unknown>)['__flyover'];
    } catch {
      /* configurable: always deletable */
    }
  }

  // ── The handle ───────────────────────────────────────────────────────────────────────────────────────────────────

  const handle: FlyoverHandle = {
    state: () => state,
    reason: () => offReason,
    togglePage,
    on(ev, fn) {
      if (ev !== 'state') return () => {};
      stateListeners.add(fn);
      return () => {
        stateListeners.delete(fn);
      };
    },
    stop() {
      if (disposed) return;
      deactivate({ announce: null });
      if (state !== 'failed') {
        offReason = 'not-a-surface';
        setState('off');
      }
      engine.dispose();
    },
  };

  const engine: Engine = {
    handle,
    pause,
    resume,
    setTier: (tier) => s?.quality.setTier(tier) ?? false,
    tier: () => s?.quality.tier() ?? null,
    stats: () => s?.gov.stats() ?? lastStats,
    status: () => ({ state, reason: offReason, cause: failKind, tier: s?.quality.tier() ?? null }),
    dispose() {
      if (disposed) return;
      disposed = true;
      for (const off of engineOffs.splice(0)) off();
      if (evalTimer !== null) win.clearTimeout(evalTimer);
      if (current === engine) current = null;
    },
  };

  // Engine-level bridge events (they outlive a session).
  engineOffs.push(
    onFlyover('setting', () => {
      userInit = true;
      said = ENGINE_SAID;
      evaluate();
    }),
    // A keystroke comes with the event (Shift + ~); its guard is checked here, off the critical path (03).
    onFlyover('toggle-page', (detail) => {
      if (pageToggleAllowed(detail, doc)) togglePage();
    }),
    onFlyover('route', () => {
      // A new page view: the page toggle's choice was for the last one (03; `?flyover=` is re-read from the URL).
      override = null;
      setPageOverride(null);
      if (s) {
        s.routeCheck = true;
        invalidateLayout(true);
      } else if (evalTimer === null) {
        // Not running: look again once the new page has rendered.
        evalTimer = win.setTimeout(() => {
          evalTimer = null;
          userInit = false;
          evaluate();
        }, 100);
      }
    }),
  );

  evaluate();
  entranceOpen = false;
  return engine;
}
