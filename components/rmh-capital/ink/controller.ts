/**
 * The live ink's loop, three-free. InkProvider starts it once. It decides whether ink may run (WebGL2, motion allowed,
 * not Still, not forced colours, not low-end, not a phone, the tab visible), loads the field chunk after the first idle and only when the page
 * has an ink element, and drives frames from gsap.ticker (never a hand-written animation frame loop):
 * measure every visible element, render the field once, copy each element's rectangle.
 *
 * Ink as position: the noise phase is the drift plus the tape's position in screens, eased. While the tape moves the
 * ink flows at full frame rate; at rest it eases down to a slow drift capped at 30 fps, and 10 fps after 8 s of stillness. Nothing runs while no ink
 * element is near the screen or the tab is hidden.
 */
import { isLowEndCapability } from '@/lib/low-end';
import { SCENE_MIN_WIDTH } from '../scene/decide';
import { gsap } from '../tape/gsap';
import { tapeStore } from '../tape/store';
import { DEFAULT_PALETTE, readPalette } from './palette';
import type { InkPalette } from './palette';
import { pointerSettling, reachPx, stepPointer } from './pointer';
import type { PointerState } from './pointer';
import { stillLeave, stillMove, stillOff } from './still';
import {
  anyVisible,
  armedStore,
  canvasOf,
  checkSafe,
  clearLive,
  copyRect,
  fieldLayout,
  heroRect,
  onRegistryChange,
  registered,
  remeasure,
  runFrame,
  setLive,
} from './registry';
import type { CopyOp, FieldLayout, HeroOp, InkEntry } from './registry';
import type { FieldHandle, FieldStats, HeroInput, PointerInput } from './types';

/** Phase units per second at rest and while the tape moves; phase units per screen of travel. */
const IDLE_RATE = 0.09;
const FLOW_RATE = 0.22;
const POS_GAIN = 0.32;
const REST_FPS = 30;
/** After this long with no tape movement and no pointer, the field drops to a slow drift (and wakes at once on any). */
const SLEEP_AFTER = 8000;
const SLEEP_FPS = 10;

type Measured = { op: CopyOp | null; hero: HeroOp | null; rect: DOMRect };

let started = false;
let field: FieldHandle | null = null;
let loading = false;
let failed = false;
let ticking = false;
let palette: InkPalette = DEFAULT_PALETTE;

let lastFrame = 0;
let rate = IDLE_RATE;
let drift = 0;
let posPhase: number | null = null;
let wake = false;
let busyAt = 0;

let layout: FieldLayout | null = null;
const pointer = { x: -1, y: -1, at: 0, gone: false, tiltX: 0, tiltY: 0, glow: 0, gx: 0.5, gy: 0.5 };
/** The eased pointer the colour mix gathers toward (pointer.ts): position and strength. */
let follow: PointerState = { x: 0, y: 0, pull: 0 };
let pointerOn = false;

const costs: number[] = [];
let lastStats: FieldStats | null = null;
let statsWanted = false;

function mq(q: string): boolean {
  return typeof matchMedia === 'function' && matchMedia(q).matches;
}

/** Whether ink may run right now. Read at the moment of acting: every input can change while the page is open. */
export function inkEligible(): boolean {
  if (typeof window === 'undefined' || failed) return false;
  if (!('WebGL2RenderingContext' in window)) return false;
  if (document.documentElement.dataset.jellyMotion === 'still') return false;
  if (!mq('(prefers-reduced-motion: no-preference)')) return false;
  if (mq('(forced-colors: active)')) return false;
  // The same rule the 3D scenes follow: not on a low-end device, and not on a phone (a coarse pointer under 820px).
  // The CSS gradient is the still for them, and three plus fiber are never fetched.
  if (isLowEndCapability()) return false;
  if (!mq('(pointer: fine)') && window.innerWidth < SCENE_MIN_WIDTH) return false;
  return true;
}

function setHtmlLive(on: boolean) {
  document.documentElement.classList.toggle('rc-ink-live', on);
}

/** True while some ink element still shows the CSS gradient (so the still follower has something to move). */
function stillShown(): boolean {
  for (const e of registered()) if (e.visible && !e.live) return true;
  return false;
}

/** The one pointer listener: passive, reads nothing from layout. A touch has no cursor, so it is ignored. */
function onPointer(e: PointerEvent) {
  if (e.pointerType === 'touch') return;
  pointer.x = e.clientX;
  pointer.y = e.clientY;
  pointer.at = performance.now();
  pointer.gone = false;
  if (stillShown()) stillMove(e.clientX, e.clientY);
}

function onLeave(e: MouseEvent) {
  if (e.relatedTarget) return;
  pointer.gone = true;
  stillLeave();
}

/** Listens while there is ink on the page and the device has a cursor (a fine pointer): never on a touch screen. */
function syncPointer() {
  const want = registered().size > 0 && mq('(pointer: fine)');
  if (want === pointerOn) return;
  pointerOn = want;
  if (want) {
    window.addEventListener('pointermove', onPointer, { passive: true });
    document.addEventListener('mouseout', onLeave, { passive: true });
  } else {
    window.removeEventListener('pointermove', onPointer);
    document.removeEventListener('mouseout', onLeave);
    stillOff();
    follow = { x: 0, y: 0, pull: 0 };
  }
}

/** Turns the ticker on or off and the canvases on or off to match the current state. */
function update() {
  const eligible = inkEligible();
  armedStore.set(Boolean(field) && eligible);
  if (!field || !eligible) {
    setHtmlLive(false);
    clearLive();
  }
  syncPointer();
  const run = Boolean(field) && eligible && document.visibilityState === 'visible' && anyVisible();
  if (run && !ticking) {
    ticking = true;
    lastFrame = 0;
    busyAt = 0;
    gsap.ticker.add(tick);
  } else if (!run && ticking) {
    ticking = false;
    gsap.ticker.remove(tick);
  }
  if (!field && !loading && eligible && registered().size > 0) scheduleLoad();
}

function scheduleLoad() {
  loading = true;
  const go = () => {
    void load();
  };
  const idle = () => {
    if (typeof requestIdleCallback === 'function') requestIdleCallback(go, { timeout: 2500 });
    else setTimeout(go, 600);
  };
  if (document.readyState === 'complete') idle();
  else window.addEventListener('load', idle, { once: true });
}

async function load() {
  try {
    const mod = await import('./InkField');
    if (failed || !inkEligible()) {
      loading = false;
      return;
    }
    palette = readPalette(document.querySelector('.rmhc-root'));
    field = await mod.createField({ palette, onLost: fail });
  } catch {
    failed = true;
  }
  loading = false;
  update();
}

/** Context lost or the chunk failed: back to the CSS gradient for the rest of the session. */
function fail() {
  failed = true;
  const f = field;
  field = null;
  update();
  try {
    f?.dispose();
  } catch {
    /* the context is already gone */
  }
}

function measure(e: InkEntry, L: FieldLayout): Measured | null {
  if (!e.visible) return null;
  const rect = e.el.getBoundingClientRect();
  if (e.hero) return { op: null, hero: heroRect(rect, e.bleed, L), rect };
  return { op: copyRect(rect, e.bleed, L, e.tone), hero: null, rect };
}

function paint(e: InkEntry, m: Measured, src: HTMLCanvasElement): boolean {
  if (!checkSafe(e)) {
    setLive(e, false);
    return false;
  }
  const ctx = canvasOf(e);
  const cv = e.canvas;
  if (!ctx || !cv) return false;
  if (m.hero) {
    const h = m.hero;
    if (cv.width !== h.cw || cv.height !== h.ch) {
      cv.width = h.cw;
      cv.height = h.ch;
    }
    ctx.drawImage(src, h.sx, h.sy, h.cw, h.ch, 0, 0, h.cw, h.ch);
  } else {
    const op = m.op;
    if (!op) return false;
    if (cv.width !== op.cw || cv.height !== op.ch) {
      cv.width = op.cw;
      cv.height = op.ch;
    }
    if (op.partial) {
      const c = palette[e.tone][1];
      ctx.fillStyle = `rgb(${c[0]} ${c[1]} ${c[2]})`;
      ctx.fillRect(0, 0, op.cw, op.ch);
    }
    ctx.drawImage(src, op.sx, op.sy, op.sw, op.sh, op.dx, op.dy, op.dw, op.dh);
  }
  setLive(e, true);
  return true;
}

function ease(cur: number, target: number, dt: number, tau: number) {
  return cur + (target - cur) * (1 - Math.exp(-dt / tau));
}

function tick() {
  const f = field;
  if (!f) return;
  const t0 = performance.now();
  const s = tapeStore.get();
  const screens = s.viewport > 0 ? s.pos / s.viewport : s.progress * 6;
  const target = screens * POS_GAIN;
  const settling = posPhase !== null && Math.abs(target - posPhase) > 0.002;
  const hot = pointerOn && t0 - pointer.at < 1200;
  const sample = { x: pointer.x, y: pointer.y, at: pointer.at, gone: pointer.gone };
  const leaning = pointerOn && pointerSettling(follow, sample, t0);
  const fast = s.moving || wake || settling || hot || leaning || rate > IDLE_RATE + 0.005;
  if (fast || !busyAt) busyAt = t0;
  const fps = t0 - busyAt > SLEEP_AFTER ? SLEEP_FPS : REST_FPS;
  if (!fast && lastFrame && t0 - lastFrame < 1000 / fps - 1.5) return;
  const dt = lastFrame ? Math.min(0.1, (t0 - lastFrame) / 1000) : 1 / 60;
  lastFrame = t0;
  wake = false;

  rate = ease(rate, s.moving ? FLOW_RATE : IDLE_RATE, dt, s.moving ? 0.25 : 0.9);
  drift += rate * dt;
  posPhase = posPhase === null ? target : ease(posPhase, target, dt, 0.18);
  follow = pointerOn ? stepPointer(follow, sample, t0, dt) : follow;
  const phase = drift + posPhase;

  const vw = document.documentElement.clientWidth || window.innerWidth;
  const vh = window.innerHeight;
  if (!layout || layout.vw !== vw || layout.vh !== vh) {
    layout = fieldLayout(vw, vh);
    remeasure();
  }
  const L = layout;

  let painted = 0;
  runFrame(
    registered(),
    (e) => measure(e, L),
    (measured) => {
      let paper = false;
      let deep = false;
      let hero: HeroInput | null = null;
      for (const [e, m] of measured) {
        if (m.hero) {
          const r = m.rect;
          const inside =
            hot && pointer.x >= r.left && pointer.x <= r.right && pointer.y >= r.top - r.height * 0.3 && pointer.y <= r.bottom + r.height * 0.3;
          const tx = hot ? (pointer.x / vw) * 2 - 1 : 0;
          const ty = hot ? (pointer.y / vh) * 2 - 1 : 0;
          pointer.tiltX = ease(pointer.tiltX, tx, dt, 0.2);
          pointer.tiltY = ease(pointer.tiltY, ty, dt, 0.2);
          pointer.glow = ease(pointer.glow, inside ? 1 : 0, dt, 0.35);
          if (inside) {
            pointer.gx = ease(pointer.gx, (pointer.x - r.left) / Math.max(1, r.width), dt, 0.12);
            pointer.gy = ease(pointer.gy, 1 - (pointer.y - r.top) / Math.max(1, r.height), dt, 0.12);
          }
          hero = { op: m.hero, tone: e.tone, tiltX: pointer.tiltX, tiltY: pointer.tiltY, glow: pointer.glow, glowX: pointer.gx, glowY: pointer.gy };
        } else if (m.op) {
          if (e.tone === 'deep') deep = true;
          else paper = true;
        }
      }
      const ptr: PointerInput = { x: follow.x, y: follow.y, radius: reachPx(vw), pull: follow.pull };
      const st = f.frame({ phase, layout: L, paper, deep, hero, pointer: ptr }, statsWanted);
      if (st) {
        lastStats = st;
        statsWanted = false;
      }
    },
    (e, m) => {
      if (paint(e, m, f.canvas)) painted++;
    },
  );
  if (painted > 0) setHtmlLive(true);

  costs.push(performance.now() - t0);
  if (costs.length > 600) costs.shift();
}

/** Starts the controller once for the session. Returns a stop function (used by tests and hot reload). */
export function startInk(): () => void {
  if (started || typeof window === 'undefined') return () => {};
  started = true;
  const offRegistry = onRegistryChange(update);
  const offTape = tapeStore.subscribe((s) => {
    if (s.moving) wake = true;
  });
  const queries = ['(prefers-reduced-motion: no-preference)', '(forced-colors: active)'].map((q) => matchMedia(q));
  for (const q of queries) q.addEventListener('change', update);
  const mo = new MutationObserver(update);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
  document.addEventListener('visibilitychange', update);
  const onResize = () => {
    layout = null;
    remeasure();
  };
  window.addEventListener('resize', onResize);
  if (import.meta.env.DEV) {
    (window as unknown as { __rcInk?: unknown }).__rcInk = {
      costs: () => costs.slice(),
      resetCosts: () => {
        costs.length = 0;
      },
      requestStats: () => {
        statsWanted = true;
      },
      stats: () => lastStats,
      state: () => ({ field: Boolean(field), failed, ticking, eligible: inkEligible(), entries: registered().size, rate, drift }),
      fail,
      canvases: () => document.querySelectorAll('canvas').length,
      tape: () => tapeStore.get(),
      why: () => ({ wake, posPhase, rate, pointerOn, lastFrame, follow }),
    };
  }
  update();
  return () => {
    offRegistry();
    offTape();
    for (const q of queries) q.removeEventListener('change', update);
    mo.disconnect();
    document.removeEventListener('visibilitychange', update);
    window.removeEventListener('resize', onResize);
    window.removeEventListener('pointermove', onPointer);
    document.removeEventListener('mouseout', onLeave);
    pointerOn = false;
    stillOff();
    if (ticking) gsap.ticker.remove(tick);
    ticking = false;
    started = false;
  };
}
