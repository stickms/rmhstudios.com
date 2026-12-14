import { SHAPE_IDS, SPECIMEN_POINTS, shapePoints, type ShapeId } from './shapes';

/**
 * THE SPECIMEN (components/shell/MarginSpecimen.tsx): a halftone body of points, drawn like the globe's dots, that takes
 * a form for each place and flows from one form into the next. Hand-written 2D canvas, no library.
 *
 * What moves it:
 *  - a new form: each point travels from where it is to its place in the new form, the points leaving in a sweep
 *    from top to bottom (900ms, times the reader's tempo);
 *  - a drag: it turns under the pointer and keeps turning when let go, slowing on its own (inertia);
 *  - the pointer passing over it: the points under it are pushed aside and spring back;
 *  - a press: it bursts outward and gathers into the next form;
 *  - the page scrolling: the form is scrubbed along the list of forms, one form per window height of scroll, so the
 *    reader holds it wherever the page stops, halfway between two forms included (owner, 2026-12-14: "as you scroll
 *    have the shape [...] change automatically like linked to the scroll so people can 'stop' halfway through a
 *    transition"); with a small spin kick.
 *
 * COST: one 2D canvas the margin's width, at most 2x DPR, 640 dots. A frame is about 640 rotations, projections and
 * `arc`s, plus a blend of two forms while the scroll is moving it, well under a millisecond. The frame loop runs only while something above is moving (IDLE-AT-REST), and
 * between those it drifts on a 20 Hz tick that stops when the specimen is off screen, the tab is hidden or unfocused,
 * or motion is Still (IDLE-WHEN-UNSEEN; lib/__tests__/raf-loop-allowlist.test.ts). Under Still a new form is simply
 * there, a press changes the form without the burst, and nothing drifts; a drag still turns it.
 */

const N = SPECIMEN_POINTS;
const MORPH_MS = 900;
const BURST_MS = 620;
const DRIFT_HZ = 20;
const DRIFT_SPEED = 0.22; // rad/s about the vertical
const PUSH_RADIUS = 36; // CSS px
const BASE_PITCH = 0.42;
/** How fast the shown form catches the scroll's form, per second (exponential: ~90% in a fifth of a second). */
const SCRUB_EASE = 12;
/** The sweep across a form as it flows: its top leaves first, by this much of the flow. */
const SWEEP = 0.35;

export interface SpecimenOptions {
  /** Motion is Still (the site's setting or the OS's reduced motion). */
  still: () => boolean;
  /** The reader's tempo multiplier (lib/tempo.ts), 1 at rest. */
  tempo?: () => number;
}

export class Specimen {
  private readonly ctx: CanvasRenderingContext2D;
  private readonly cur = new Float32Array(N * 3);
  private from = new Float32Array(N * 3);
  /** The form the scroll has reached: `base`, and `scrub` forms past it along the list, eased into `shown`. */
  private readonly to = new Float32Array(N * 3);
  private base: ShapeId;
  private scrub = 0;
  private shown = 0;
  private toAt = NaN;
  private toBase: ShapeId | null = null;
  private morphAt = -Infinity;
  private morphMs = MORPH_MS;
  private burstAt = -Infinity;
  private readonly push = new Float32Array(N * 2);
  private pushing = false;
  private yaw = 0.6;
  private pitch = BASE_PITCH;
  private vyaw = 0;
  private vpitch = 0;
  private dragging = false;
  private pointer: { x: number; y: number } | null = null;
  private size = { w: 0, h: 0, dpr: 1 };
  private ink = '#000';
  private accent = '#f00';
  private frames = 0;
  private raf = 0;
  private tick: ReturnType<typeof setTimeout> | null = null;
  private last = 0;
  private seen = true;
  private disposed = false;
  private readonly off: (() => void)[] = [];

  constructor(
    private readonly canvas: HTMLCanvasElement,
    shape: ShapeId,
    private readonly o: SpecimenOptions,
  ) {
    this.ctx = canvas.getContext('2d')!;
    this.base = shape;
    this.scrub = this.shown = this.scrollForms();
    this.aim();
    this.cur.set(this.to);
    this.from.set(this.to);
    this.readColours();
    this.resize();

    const ro = new ResizeObserver(() => {
      this.resize();
      this.draw();
    });
    ro.observe(canvas);
    this.off.push(() => ro.disconnect());
    const io = new IntersectionObserver(([entry]) => {
      this.seen = entry?.isIntersecting ?? true;
      this.wake();
    });
    io.observe(canvas);
    this.off.push(() => io.disconnect());
    const on = (t: EventTarget, type: string, fn: () => void) => {
      t.addEventListener(type, fn, { passive: true });
      this.off.push(() => t.removeEventListener(type, fn));
    };
    on(document, 'visibilitychange', () => this.wake());
    on(window, 'focus', () => this.wake());
    let lastY = window.scrollY;
    on(window, 'scroll', () => {
      const dy = window.scrollY - lastY;
      lastY = window.scrollY;
      this.scrub = this.scrollForms();
      if (this.o.still()) {
        // Still: the form follows the scroll exactly, with no easing and no spin.
        this.shown = this.scrub;
        if (this.morphAt === -Infinity) {
          this.aim();
          this.cur.set(this.to);
          this.draw();
        }
        return;
      }
      if (!this.seen) return;
      if (Math.abs(this.scrub - this.shown) > 1) {
        // A jump (a new page, Home or End, a restored scroll): one timed flow to where the page is now, not a race
        // through every form between.
        this.from.set(this.cur);
        this.shown = this.scrub;
        this.aim();
        this.morphMs = MORPH_MS * (this.o.tempo?.() ?? 1);
        this.morphAt = performance.now();
      }
      this.vyaw = Math.max(-4, Math.min(4, this.vyaw + dy * 0.0008));
      this.wake();
    });
    // Theme changes repaint in the new inks.
    const mo = new MutationObserver(() => {
      this.readColours();
      this.draw();
    });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme'] });
    this.off.push(() => mo.disconnect());
    this.bindPointer();
    this.draw();
    this.wake();
  }

  /** Flow into `shape` (the scroll then carries on from it); with `burst`, burst outward first. */
  setShape(shape: ShapeId, burst = false): void {
    if (shape === this.base && !burst) return;
    this.from.set(this.cur);
    this.base = shape;
    this.aim();
    const now = performance.now();
    if (this.o.still()) {
      this.cur.set(this.to);
      this.from.set(this.to);
      this.morphAt = -Infinity;
      this.draw();
      return;
    }
    const tempo = this.o.tempo?.() ?? 1;
    this.morphMs = MORPH_MS * tempo;
    this.morphAt = now;
    if (burst) {
      this.burstAt = now;
      this.vyaw += 2.4;
    }
    this.wake();
  }

  /** The page's scroll, in forms: one form per window height. */
  private scrollForms(): number {
    return Math.max(0, window.scrollY) / Math.max(320, window.innerHeight);
  }

  /** `to`: the form at `shown`, between two forms of the list when the scroll stopped between them. */
  private aim(): void {
    const at = this.shown;
    if (at === this.toAt && this.toBase === this.base) return;
    this.toAt = at;
    this.toBase = this.base;
    const k = Math.floor(at);
    const f = at - k;
    const start = SHAPE_IDS.indexOf(this.base);
    const a = shapePoints(SHAPE_IDS[(start + k) % SHAPE_IDS.length]!);
    if (f < 1e-4) {
      this.to.set(a);
      return;
    }
    const b = shapePoints(SHAPE_IDS[(start + k + 1) % SHAPE_IDS.length]!);
    // The same sweep as a timed flow: the new form's top arrives first, so a stop halfway shows it half made.
    for (let i = 0; i < N; i++) {
      const lag = ((1 - b[i * 3 + 1]!) / 2) * SWEEP;
      // Smoothstep, gentler than the timed flow's ease, so each stretch of scroll moves the form about as much.
      const u = Math.min(1, Math.max(0, f * (1 + SWEEP) - lag));
      const e = u * u * (3 - 2 * u);
      for (let c = 0; c < 3; c++) {
        const j = i * 3 + c;
        this.to[j] = a[j]! + (b[j]! - a[j]!) * e;
      }
    }
  }

  dispose(): void {
    this.disposed = true;
    cancelAnimationFrame(this.raf);
    if (this.tick) clearTimeout(this.tick);
    for (const off of this.off.splice(0)) off();
  }

  private bindPointer(): void {
    const c = this.canvas;
    let start: { x: number; y: number; t: number } | null = null;
    let lastMove = { x: 0, y: 0, t: 0 };
    const local = (e: PointerEvent) => {
      const r = c.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top };
    };
    const down = (e: PointerEvent) => {
      if (e.button !== 0) return;
      c.setPointerCapture(e.pointerId);
      start = { x: e.clientX, y: e.clientY, t: performance.now() };
      lastMove = { x: e.clientX, y: e.clientY, t: start.t };
      this.dragging = true;
      this.vyaw = 0;
      this.vpitch = 0;
      this.wake();
    };
    const move = (e: PointerEvent) => {
      this.pointer = local(e);
      if (this.dragging && start) {
        const now = performance.now();
        const dx = e.clientX - lastMove.x;
        const dy = e.clientY - lastMove.y;
        const dt = Math.max(1, now - lastMove.t) / 1000;
        this.yaw += dx * 0.012;
        this.pitch = Math.max(-1.3, Math.min(1.3, this.pitch + dy * 0.012));
        this.vyaw = (dx * 0.012) / dt;
        this.vpitch = (dy * 0.012) / dt;
        lastMove = { x: e.clientX, y: e.clientY, t: now };
      }
      this.wake();
    };
    const up = (e: PointerEvent) => {
      const s = start;
      start = null;
      this.dragging = false;
      // A press that did not travel is a press: the next form (MarginSpecimen listens for it).
      if (s && Math.hypot(e.clientX - s.x, e.clientY - s.y) < 5) {
        this.vyaw = 0;
        this.vpitch = 0;
        c.dispatchEvent(new CustomEvent('specimen-press'));
      }
      // A release that stopped before it let go keeps no spin.
      if (performance.now() - lastMove.t > 80) {
        this.vyaw = 0;
        this.vpitch = 0;
      }
      this.wake();
    };
    const leave = () => {
      this.pointer = null;
      this.wake();
    };
    c.addEventListener('pointerdown', down);
    c.addEventListener('pointermove', move);
    c.addEventListener('pointerup', up);
    c.addEventListener('pointercancel', up);
    c.addEventListener('pointerleave', leave);
    this.off.push(() => {
      c.removeEventListener('pointerdown', down);
      c.removeEventListener('pointermove', move);
      c.removeEventListener('pointerup', up);
      c.removeEventListener('pointercancel', up);
      c.removeEventListener('pointerleave', leave);
    });
  }

  private readColours(): void {
    const cs = getComputedStyle(this.canvas);
    this.ink = cs.color || '#000';
    this.accent = cs.getPropertyValue('--specimen-accent').trim() || this.ink;
  }

  private resize(): void {
    const r = this.canvas.getBoundingClientRect();
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const w = Math.max(1, Math.round(r.width));
    const h = Math.max(1, Math.round(r.height));
    if (w === this.size.w && h === this.size.h && dpr === this.size.dpr) return;
    this.size = { w, h, dpr };
    this.canvas.width = Math.round(w * dpr);
    this.canvas.height = Math.round(h * dpr);
  }

  /** Is anything moving that the frame loop must follow? */
  private busy(now: number): boolean {
    return (
      this.dragging ||
      now - this.morphAt < this.morphMs * (1 + SWEEP) ||
      now - this.burstAt < BURST_MS ||
      Math.abs(this.vyaw) > 0.02 ||
      Math.abs(this.vpitch) > 0.02 ||
      Math.abs(this.pitch - BASE_PITCH) > 0.002 ||
      Math.abs(this.scrub - this.shown) > 0.0005 ||
      this.pushing ||
      this.pointer !== null
    );
  }

  /** May the specimen drift on its own? */
  private drifts(): boolean {
    return this.seen && !document.hidden && document.hasFocus() && !this.o.still();
  }

  private wake(): void {
    if (this.disposed || this.raf) return;
    if (this.tick) {
      clearTimeout(this.tick);
      this.tick = null;
    }
    this.last = performance.now();
    this.raf = requestAnimationFrame(this.frame);
  }

  private readonly frame = (now: number): void => {
    this.raf = 0;
    if (this.disposed) return;
    const dt = Math.min(0.05, Math.max(0, (now - this.last) / 1000));
    this.last = now;
    this.step(now, dt);
    this.draw(now);
    if (++this.frames % 90 === 0) this.readColours();
    if (this.busy(now)) {
      this.raf = requestAnimationFrame(this.frame);
    } else if (this.drifts()) {
      // At rest: the slow drift, on a 20 Hz tick.
      this.tick = setTimeout(() => {
        this.tick = null;
        this.last = performance.now() - 1000 / DRIFT_HZ;
        this.raf = requestAnimationFrame(this.frame);
      }, 1000 / DRIFT_HZ);
    }
  };

  private step(now: number, dt: number): void {
    // Turning: the drag sets it; let go, it coasts and slows; at rest it drifts and the tilt settles back.
    if (!this.dragging) {
      const drift = this.drifts() ? DRIFT_SPEED : 0;
      this.yaw += (this.vyaw + drift) * dt;
      this.pitch += this.vpitch * dt;
      const decay = Math.pow(0.06, dt);
      this.vyaw *= decay;
      this.vpitch *= decay;
      this.pitch += (BASE_PITCH - this.pitch) * Math.min(1, dt * 2.2);
    }
    // The scroll's form, eased after the scroll so a wheel's steps read as one movement.
    if (this.o.still() || Math.abs(this.scrub - this.shown) <= 0.0005) this.shown = this.scrub;
    else this.shown += (this.scrub - this.shown) * (1 - Math.exp(-dt * SCRUB_EASE));
    this.aim();
    // The flow from one form to the next, swept from the top of the form to the bottom.
    const t = (now - this.morphAt) / this.morphMs;
    if (t < 1 + SWEEP) {
      for (let i = 0; i < N; i++) {
        const lag = ((1 - this.to[i * 3 + 1]!) / 2) * SWEEP;
        const k = ease(Math.min(1, Math.max(0, (t - lag) / 1)));
        for (let a = 0; a < 3; a++) {
          const j = i * 3 + a;
          this.cur[j] = this.from[j]! + (this.to[j]! - this.from[j]!) * k;
        }
      }
    } else {
      // At rest, or the flow done: the form is the scroll's.
      this.cur.set(this.to);
      this.morphAt = -Infinity;
    }
    // The pointer's push: points under it move aside, and every push springs back.
    let any = false;
    const springBack = Math.pow(0.002, dt);
    for (let i = 0; i < N * 2; i++) {
      this.push[i]! *= springBack;
      if (Math.abs(this.push[i]!) > 0.15) any = true;
    }
    this.pushing = any;
  }

  private draw(now = performance.now()): void {
    const { w, h, dpr } = this.size;
    const ctx = this.ctx;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const cx = w / 2;
    const cy = h / 2;
    const R = Math.min(w, h) * 0.38;
    const bt = (now - this.burstAt) / BURST_MS;
    const burst = bt >= 0 && bt < 1 ? Math.sin(Math.PI * bt) * 0.55 : 0;
    const cyaw = Math.cos(this.yaw);
    const syaw = Math.sin(this.yaw);
    const cp = Math.cos(this.pitch);
    const sp = Math.sin(this.pitch);
    const p = this.pointer;
    for (let i = 0; i < N; i++) {
      let x = this.cur[i * 3]!;
      let y = this.cur[i * 3 + 1]!;
      let z = this.cur[i * 3 + 2]!;
      if (burst) {
        const s = 1 + burst * (0.6 + 0.4 * Math.sin(i * 1.7));
        x *= s;
        y *= s;
        z *= s;
      }
      // Turn about the vertical, then tilt toward the viewer.
      const x1 = x * cyaw + z * syaw;
      const z1 = -x * syaw + z * cyaw;
      const y2 = y * cp - z1 * sp;
      const z2 = y * sp + z1 * cp;
      const f = 3.2 / (3.2 - z2);
      let sx = cx + x1 * R * f;
      let sy = cy - y2 * R * f;
      if (p) {
        const dx = sx + this.push[i * 2]! - p.x;
        const dy = sy + this.push[i * 2 + 1]! - p.y;
        const d = Math.hypot(dx, dy);
        if (d < PUSH_RADIUS && d > 0.01) {
          const k = ((PUSH_RADIUS - d) / PUSH_RADIUS) * 2.4;
          this.push[i * 2]! += (dx / d) * k;
          this.push[i * 2 + 1]! += (dy / d) * k;
          this.pushing = true;
        }
      }
      sx += this.push[i * 2]!;
      sy += this.push[i * 2 + 1]!;
      const depth = (z2 + 1) / 2; // 0 far, 1 near
      const lit = i % 29 === 0;
      ctx.globalAlpha = lit ? 0.55 + depth * 0.45 : 0.14 + depth * 0.62;
      ctx.fillStyle = lit ? this.accent : this.ink;
      const r = (lit ? 1.9 : 0.75 + depth * 0.85) * f;
      ctx.beginPath();
      ctx.arc(sx, sy, r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalAlpha = 1;
  }
}

function ease(t: number): number {
  return t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2;
}
