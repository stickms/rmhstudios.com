/**
 * Tearing today's sheet off the pad (DayPad.tsx). The page's sheet is SVG; from the moment a corner lifts until the
 * sheet is on the pile, this draws it on one canvas over the pad and the pile instead, and at rest the canvas is empty.
 *
 * Three ways in. The pointer over the sheet lifts its corner. Dragging the corner pulls it, and letting go short of
 * half way lays it down again. `tear()` (a click, the button, a key) does the whole pull. One frame loop serves all
 * three and stops the frame the paper is still.
 *
 * Timing: the pull takes 0.36s, the flight 0.72s on Recto's crossing curve, `cubic-bezier(0.65, 0, 0.25, 1)`
 * (REFERENCES.md).
 */
import { motionStill } from '@/lib/appearance/prefs';
import { clamp01, lerp } from '@/lib/core/math';
import { hapticsEnabled, vibrate } from '@/lib/shared/platform';
import { drawFree, drawPeel, foldFor, reachable, tornShare, type Paper, type Point } from './paper';
import { placeNumerals, SHEET, SHEET_OUTLINE, type SheetFace } from './sheet-face';

/** Where the sheet lands: the middle of the pile's next line, its width and its lie. */
export interface Landing extends Point {
  width: number;
  turn: number;
}

export interface TearHost {
  canvas: HTMLCanvasElement;
  /** The box the sheet fills exactly. */
  pad: HTMLElement;
  /** Where a drag starts; also the part of the sheet that holds a finger back from scrolling. */
  corner: HTMLElement;
  rtl: boolean;
  face: SheetFace;
  /** In the canvas's own coordinates. */
  landing: () => Landing;
  /** The sheet is coming off: nothing stops it from here. */
  onTear: () => void;
  /** The sheet is on the pile. */
  onLand: () => void;
}

export interface Tear {
  tear: () => void;
  /** Lift the corner once and let it fall, to show that it moves. */
  hint: () => void;
  dispose: () => void;
}

const PULL_MS = 360;
const FLIGHT_MS = 720;
const UNROLL_MS = 250;
/** How far a hovered corner lifts, as a share of the sheet's width. */
const LIFT = 0.13;

const smooth = (k: number) => k * k * (3 - 2 * k);
const out = (k: number) => 1 - (1 - k) ** 3;

/** cubic-bezier(0.65, 0, 0.25, 1), solved for x by halving. */
export function crossing(x: number): number {
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 18; i++) {
    const u = (lo + hi) / 2;
    const at = 3 * (1 - u) ** 2 * u * 0.65 + 3 * (1 - u) * u * u * 0.25 + u ** 3;
    if (at < x) lo = u;
    else hi = u;
  }
  const u = (lo + hi) / 2;
  return 3 * (1 - u) * u * u + u ** 3;
}

/** The sheet's two faces, drawn at device pixels in the colours and the face the page's own sheet computed to. */
function printPaper(pad: HTMLElement, face: SheetFace, rtl: boolean, w: number, h: number, dpr: number): Paper | null {
  const paper = pad.querySelector('.td-sheet--today .td-sheet__paper');
  const label = pad.querySelector('.td-sheet--today .td-sheet__label');
  const day = pad.querySelector('.td-sheet--today .td-sheet__day');
  const rest = pad.querySelector('.td-pad__rest');
  if (!paper || !label || !day || !rest) return null;
  const paperStyle = getComputedStyle(paper);
  const labelStyle = getComputedStyle(label);
  const restStyle = getComputedStyle(rest);
  const dayFill = getComputedStyle(day).fill;
  const outline = new Path2D(SHEET_OUTLINE);
  const print = (back: boolean) => {
    const c = document.createElement('canvas');
    c.width = Math.round(w * dpr);
    c.height = Math.round(h * dpr);
    const ctx = c.getContext('2d');
    if (!ctx) return null;
    ctx.scale(c.width / SHEET.w, c.height / SHEET.h);
    ctx.fillStyle = back ? restStyle.backgroundColor : paperStyle.fill;
    ctx.fill(outline);
    // Through the back of a sheet the ink shows as a trace.
    ctx.globalAlpha = back ? 0.07 : 1;
    ctx.strokeStyle = paperStyle.stroke;
    ctx.lineWidth = Number.parseFloat(paperStyle.strokeWidth) || 1;
    if (!back) ctx.stroke(outline);
    const x = rtl ? SHEET.w - SHEET.inset : SHEET.inset;
    ctx.textAlign = rtl ? 'right' : 'left';
    ctx.direction = rtl ? 'rtl' : 'ltr';
    ctx.fillStyle = labelStyle.fill;
    ctx.font = `${labelStyle.fontWeight} ${SHEET.label}px ${labelStyle.fontFamily}`;
    ctx.fillText(face.month, x, SHEET.month);
    ctx.fillText(face.weekday, x, SHEET.weekday);
    ctx.fillStyle = dayFill;
    const numerals = placeNumerals(face.day, rtl);
    if (numerals) {
      for (const n of numerals) {
        ctx.save();
        ctx.translate(n.x, SHEET.base);
        ctx.scale(SHEET.size / 1000, SHEET.size / 1000);
        ctx.fill(new Path2D(n.d));
        ctx.restore();
      }
    } else {
      ctx.font = `700 ${SHEET.size}px ${labelStyle.fontFamily}`;
      ctx.fillText(face.day, x, SHEET.base);
    }
    return c;
  };
  const front = print(false);
  const back = print(true);
  return front && back ? { front, back, w, h, edge: dayFill, rim: restStyle.color } : null;
}

type Mode = 'rest' | 'lift' | 'hold' | 'away' | 'gone';

export function createTear(host: TearHost): Tear {
  const { canvas, pad, corner: grip } = host;
  const ctx = canvas.getContext('2d');
  let mode: Mode = 'rest';
  let paper: Paper | null = null;
  let dpr = 1;
  let origin: Point = { x: 0, y: 0 };
  let corner: Point = { x: 0, y: 0 };
  // How far the corner has come from its place, and how fast it is going.
  let pull: Point = { x: 0, y: 0 };
  let speed: Point = { x: 0, y: 0 };
  let goal: Point = { x: 0, y: 0 };
  let raf = 0;
  let last = 0;
  let hintTimer = 0;
  // The flight.
  let started = 0;
  let from: Point = { x: 0, y: 0 };
  let pullFor = PULL_MS;
  let ripped = false;
  let landing: Landing | null = null;
  // The hand.
  let grab: Point | null = null;
  let pressed: Point = { x: 0, y: 0 };
  let moved = 0;
  // The click that follows a drag the reader let go of is not a click.
  let dragged = false;

  const side = host.rtl ? -1 : 1;

  /** Measure, print the paper and take the drawing over from the page. False when there is no canvas to draw on. */
  const lift = (): boolean => {
    if (paper) return true;
    if (!ctx) return false;
    const box = canvas.getBoundingClientRect();
    const sheet = pad.getBoundingClientRect();
    if (!box.width || !sheet.width) return false;
    dpr = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = Math.round(box.width * dpr);
    canvas.height = Math.round(box.height * dpr);
    origin = { x: sheet.left - box.left, y: sheet.top - box.top };
    corner = { x: side > 0 ? sheet.width : 0, y: sheet.height };
    paper = printPaper(pad, host.face, host.rtl, sheet.width, sheet.height, dpr);
    if (!paper) return false;
    pad.dataset.lifted = '';
    return true;
  };

  const settle = () => {
    paper = null;
    ctx?.setTransform(1, 0, 0, 1, 0, 0);
    ctx?.clearRect(0, 0, canvas.width, canvas.height);
    delete pad.dataset.lifted;
  };

  const wake = () => {
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  };

  const drawAttached = () => {
    if (!ctx || !paper) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, canvas.width / dpr, canvas.height / dpr);
    ctx.translate(origin.x, origin.y);
    drawPeel(ctx, paper, foldFor(corner, reachableHand()));
  };
  const reachableHand = (): Point => {
    const hand = { x: corner.x + pull.x, y: corner.y + pull.y };
    return Math.hypot(pull.x, pull.y) < 0.5 ? hand : reachable(corner, hand);
  };

  const drawAway = (t: number) => {
    if (!ctx || !paper || !landing) return;
    const fly = clamp01((t - pullFor) / FLIGHT_MS);
    const e = crossing(fly);
    const unroll = out(clamp01((t - pullFor) / UNROLL_MS));
    if (t < pullFor) {
      const k = t / pullFor;
      const full = { x: -side * paper.w * 0.6, y: -paper.h * 0.52 };
      // Out along the sheet first, then up: a hand's arc, not a ruler's.
      pull = { x: lerp(from.x, full.x, smooth(k)), y: lerp(from.y, full.y, smooth(k) ** 1.35) };
      drawAttached();
      return;
    }
    const start = { x: origin.x + paper.w / 2, y: origin.y + paper.h / 2 };
    const by = { x: lerp(start.x, landing.x, 0.62), y: Math.min(start.y, landing.y) - paper.h * 0.06 };
    const q = 1 - e;
    const x = q * q * start.x + 2 * q * e * by.x + e * e * landing.x;
    const y = q * q * start.y + 2 * q * e * by.y + e * e * landing.y;
    const scale = lerp(1, landing.width / paper.w, e);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, canvas.width / dpr, canvas.height / dpr);
    ctx.translate(x, y);
    ctx.rotate(landing.turn * e + side * 0.16 * Math.sin(Math.PI * fly));
    ctx.scale(scale, scale);
    if (unroll < 0.995) {
      const hand = { x: corner.x + pull.x * (1 - unroll), y: corner.y + pull.y * (1 - unroll) };
      ctx.translate(-paper.w / 2, -paper.h / 2);
      drawPeel(ctx, paper, foldFor(corner, hand));
      return;
    }
    const drop = clamp01((t - pullFor - UNROLL_MS * 0.8) / (FLIGHT_MS - UNROLL_MS * 0.8));
    drawFree(ctx, paper, { tilt: (Math.PI / 2) * smooth(drop), bend: 1.5 * Math.sin(Math.PI * drop) * (1 - drop * 0.4) });
  };

  function frame(now: number) {
    raf = 0;
    const dt = Math.min(0.032, Math.max(0.001, (now - last) / 1000));
    last = now;
    if (mode === 'away') {
      if (!started) started = now;
      const t = now - started;
      if (t >= pullFor && !ripped) {
        ripped = true;
        if (hapticsEnabled()) vibrate(10);
      }
      drawAway(Math.min(t, pullFor + FLIGHT_MS));
      if (t >= pullFor + FLIGHT_MS) {
        mode = 'gone';
        host.onLand();
        // The pile draws the sheet from here; the canvas holds its last frame until it has.
        raf = requestAnimationFrame(() => {
          raf = requestAnimationFrame(() => {
            raf = 0;
            settle();
          });
        });
        return;
      }
      raf = requestAnimationFrame(frame);
      return;
    }
    // A damped spring to the goal: stiff under a hand, soft when the sheet is let go.
    const k = mode === 'hold' ? 900 : 190;
    const c = mode === 'hold' ? 60 : 21;
    for (let i = 0; i < 2; i++) {
      const h = dt / 2;
      speed.x += (k * (goal.x - pull.x) - c * speed.x) * h;
      speed.y += (k * (goal.y - pull.y) - c * speed.y) * h;
      pull.x += speed.x * h;
      pull.y += speed.y * h;
    }
    drawAttached();
    if (mode === 'hold' && paper) {
      const fold = foldFor(corner, reachableHand());
      if (fold && tornShare(fold, paper.w) > 0.55) {
        tear();
        return;
      }
    }
    const settled =
      Math.hypot(goal.x - pull.x, goal.y - pull.y) < 0.3 && Math.hypot(speed.x, speed.y) < 4;
    if (settled) {
      if (mode === 'lift' && !goal.x && !goal.y) {
        mode = 'rest';
        pull = { x: 0, y: 0 };
        speed = { x: 0, y: 0 };
        settle();
      }
      return;
    }
    raf = requestAnimationFrame(frame);
  }

  function tear() {
    if (mode === 'away' || mode === 'gone') return;
    window.clearTimeout(hintTimer);
    grab = null;
    host.onTear();
    if (motionStill() || !lift() || !paper) {
      cancelAnimationFrame(raf);
      raf = 0;
      mode = 'gone';
      host.onLand();
      settle();
      return;
    }
    mode = 'away';
    started = 0;
    ripped = false;
    from = { ...pull };
    // A corner already half way up has less far to go.
    pullFor = PULL_MS * (1 - 0.75 * clamp01(Math.hypot(pull.x, pull.y) / (paper.w * 0.75)));
    landing = host.landing();
    wake();
  }

  const moving = () => mode === 'away' || mode === 'gone' || motionStill();
  const raise = (share: number) => {
    if (moving() || mode === 'hold' || !lift() || !paper) return;
    mode = 'lift';
    goal = { x: -side * paper.w * share, y: -paper.w * share * 0.8 };
    wake();
  };
  const lower = () => {
    if (mode !== 'lift' && mode !== 'hold') return;
    mode = 'lift';
    goal = { x: 0, y: 0 };
    wake();
  };

  const enter = (e: PointerEvent) => {
    if (e.pointerType === 'mouse') raise(LIFT);
  };
  const leave = () => {
    if (!grab) lower();
  };
  const down = (e: PointerEvent) => {
    if (moving() || e.button !== 0) return;
    window.clearTimeout(hintTimer);
    if (!lift()) return;
    // Hold the sheet where the corner is, so the paper does not jump to the finger.
    grab = { x: e.clientX - pull.x, y: e.clientY - pull.y };
    pressed = { x: e.clientX, y: e.clientY };
    moved = 0;
    dragged = false;
    grip.setPointerCapture(e.pointerId);
    mode = 'hold';
    goal = { ...pull };
    wake();
  };
  const move = (e: PointerEvent) => {
    if (!grab || mode !== 'hold') return;
    moved = Math.max(moved, Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y));
    goal = { x: e.clientX - grab.x, y: e.clientY - grab.y };
    wake();
  };
  const up = () => {
    if (!grab) return;
    grab = null;
    dragged = moved >= 6;
    // A press that went nowhere is a click, and the click tears.
    if (!dragged) return;
    if (paper && Math.hypot(pull.x, pull.y) > paper.w * 0.5) tear();
    else lower();
  };
  const cancel = () => {
    if (!grab) return;
    grab = null;
    lower();
  };
  const press = () => {
    if (!dragged) tear();
    dragged = false;
  };

  pad.addEventListener('pointerenter', enter);
  pad.addEventListener('pointerleave', leave);
  pad.addEventListener('click', press);
  grip.addEventListener('pointerdown', down);
  grip.addEventListener('pointermove', move);
  grip.addEventListener('pointerup', up);
  grip.addEventListener('pointercancel', cancel);

  return {
    tear,
    hint: () => {
      if (mode !== 'rest' || motionStill()) return;
      raise(LIFT * 1.15);
      hintTimer = window.setTimeout(lower, 520);
    },
    dispose: () => {
      window.clearTimeout(hintTimer);
      cancelAnimationFrame(raf);
      raf = 0;
      settle();
      pad.removeEventListener('pointerenter', enter);
      pad.removeEventListener('pointerleave', leave);
      pad.removeEventListener('click', press);
      grip.removeEventListener('pointerdown', down);
      grip.removeEventListener('pointermove', move);
      grip.removeEventListener('pointerup', up);
      grip.removeEventListener('pointercancel', cancel);
    },
  };
}
