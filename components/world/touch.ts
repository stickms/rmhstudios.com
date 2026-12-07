/**
 * A finger on the world (docs/world.md "Touch"): pure numbers, shared by the overlay, the engine and their tests.
 *
 * While the world owns a gesture the browser's own scrolling and its momentum are gone, so the world keeps its own: a
 * finger moves along scroll's one track (bend.ts) in step, its release velocity is measured over the last moments of
 * the drag (`Velocity`), and a fling carries on from it, decaying exponentially as iOS and Android scrolling do
 * (`Fling`, a time constant of `FLING_TAU`). A new touch catches the fling at once. A touch that never moves more than
 * `TAP_SLOP` from where it went down, and is not held, is a tap; anything else never is.
 */
import { settleDelta, SETTLE_IDLE_MS } from './bend';

/** How far a finger may wander and still tap, in CSS px (from where it went down). */
export const TAP_SLOP = 10;
/**
 * On an armed page a touch heading up the screen is claimed from this far (WorldOverlay): its moves are cancelled from
 * here, under every browser's own scroll slop (Android's is about 8dp), so the page never starts a native scroll that
 * would leave the moves after it uncancellable. The world is shown only at TAP_SLOP.
 */
export const CLAIM_SLOP = 4;
/** A touch held this long is a long-press, never a tap (ms). */
export const TAP_HOLD = 500;
/** The fling's time constant (s): its speed falls by e every FLING_TAU, as a native scroll's momentum does. */
export const FLING_TAU = 0.325;
/** Below this speed (px/s) a release does not fling, and a fling stops. */
export const FLING_MIN = 40;
/** The fastest fling (px/s), as the platforms cap theirs. */
export const FLING_MAX = 8000;
/** The release velocity is measured over this much of the drag's end (ms). */
const WINDOW_MS = 100;
/** A finger that rested this long before lifting does not fling (ms). */
const REST_MS = 60;

/** Whether a touch was a tap: it moved at most `TAP_SLOP` from where it went down and was not held. */
export function isTap(dx: number, dy: number, heldMs: number): boolean {
  return Math.hypot(dx, dy) <= TAP_SLOP && heldMs < TAP_HOLD;
}

/**
 * Whether a press caught the world moving, so its release is not a tap (a touch stopping a scroll's momentum is not):
 * a fling in flight, the page still gliding on, or a touch the overlay already grabbed that caught either. A mouse's
 * click always follows: a wheel's glide, or a trackpad's inertia, never swallows it.
 */
export function pressCaught(pointerType: string, flinging: boolean, gliding: boolean, grabbedCaught: boolean): boolean {
  return pointerType !== 'mouse' && (flinging || gliding || grabbedCaught);
}

/**
 * The finger's velocity along the track (px/s, positive down the page), from its last moves: a least-squares slope
 * over the last `WINDOW_MS` of positions, so one uneven event does not throw the fling. Positions are the track's
 * running total of finger moves, so a gesture that began on the page and goes on in the world is one line.
 */
export class Velocity {
  private t: number[] = [];
  private y: number[] = [];
  private at = 0;

  reset(): void {
    this.t.length = this.y.length = 0;
    this.at = 0;
  }

  /** The finger moved the page `delta` px (positive down) at `ms`. */
  add(delta: number, ms: number): void {
    this.at += delta;
    this.t.push(ms);
    this.y.push(this.at);
    while (this.t.length > 2 && ms - this.t[0] > WINDOW_MS) {
      this.t.shift();
      this.y.shift();
    }
  }

  /** The velocity at a release at `ms`: 0 when the finger rested before lifting, or moved too little to tell. */
  release(ms: number): number {
    const n = this.t.length;
    if (n < 2 || ms - this.t[n - 1] > REST_MS) return 0;
    let mt = 0;
    let my = 0;
    for (let i = 0; i < n; i++) {
      mt += this.t[i];
      my += this.y[i];
    }
    mt /= n;
    my /= n;
    let num = 0;
    let den = 0;
    for (let i = 0; i < n; i++) {
      num += (this.t[i] - mt) * (this.y[i] - my);
      den += (this.t[i] - mt) ** 2;
    }
    if (den <= 0) return 0;
    const v = (num / den) * 1000;
    return Math.max(-FLING_MAX, Math.min(FLING_MAX, v));
  }
}

/**
 * One step of a fling of speed `v` px/s over `dt` s, solved exactly for exponential decay (so it is the same at any
 * frame rate): how far it moves, and its speed after.
 */
export function flingStep(v: number, dt: number, tau = FLING_TAU): [delta: number, v: number] {
  const k = Math.exp(-dt / tau);
  return [v * tau * (1 - k), v * k];
}

/** How far a fling of speed `v` will carry in all (px): `v · FLING_TAU`. */
export const flingReach = (v: number, tau = FLING_TAU): number => v * tau;

/** A fling in flight: started on a release, stepped every frame, caught by the next touch. */
export class Fling {
  v = 0;

  get active(): boolean {
    return this.v !== 0;
  }

  /** Start from a release at `v` px/s; too slow a release does not fling. */
  start(v: number): void {
    this.v = Math.abs(v) >= FLING_MIN ? Math.max(-FLING_MAX, Math.min(FLING_MAX, v)) : 0;
  }

  /** Caught (a new touch), or run into an end of the track. */
  stop(): void {
    this.v = 0;
  }

  /** The distance to move this frame, `dt` s; 0 once it has died away. */
  step(dt: number): number {
    if (!this.v) return 0;
    const [d, v] = flingStep(this.v, dt);
    this.v = Math.abs(v) < FLING_MIN ? 0 : v;
    return d;
  }
}

/**
 * The reader's hand on the world (engine.ts), the one place its state is kept: whether a finger holds the world, when
 * scroll input last moved the track, the release velocity, the fling, and whether the touch now down caught motion.
 * The engine's frame asks it to carry a fling on (`carry`) and whether a bend left inside the fade settles (`settle`).
 */
export class Gesture {
  readonly velocity = new Velocity();
  readonly fling = new Fling();
  /** A finger is down on the world: from a touch that caught it (`grab`) or a drag, until it lifts or is cancelled. */
  held = false;
  /** When scroll input last moved the track, in ms (`performance.now()`). */
  inputAt = -Infinity;
  /** The touch now down caught motion (a fling, or the camera still gliding on): lifting it is never a tap. */
  caught = false;

  /** Scroll input moved the track at `now` ms. */
  moved(now: number): void {
    this.inputAt = now;
  }

  /** A finger's move while the world owns the gesture: `delta` px down the page, at `ms`. */
  drag(delta: number, ms: number): void {
    this.held = true;
    this.velocity.add(delta, ms);
  }

  /** A new touch on the world: it catches a fling at once, and `moving` says the camera was still gliding. */
  grab(moving = false): void {
    this.held = true;
    this.caught = this.fling.active || moving;
    this.fling.stop();
    this.velocity.reset();
  }

  /** The finger lifted at `ms`, or the touch was cancelled (which never flings): the fling it leaves with starts. */
  release(ms: number, cancelled = false): void {
    const v = cancelled ? 0 : this.velocity.release(ms);
    this.velocity.reset();
    this.held = false;
    this.fling.start(v);
  }

  /** Everything let go and stopped: the world hidden, or a wheel or a key took over. */
  halt(): void {
    this.held = false;
    this.fling.stop();
    this.velocity.reset();
  }

  /**
   * One frame of a fling, `dt` s: `move` moves the track by a delta and returns where it is then (`at` before). At
   * either end it is spent: where the track no longer moves (the page's end), or at 0 when `flat` (the hand-back), so
   * it never carries past the hand-back into the flat page, nor bounces off it. A frame with no time gone moves nothing.
   */
  carry(dt: number, at: number, move: (delta: number) => number, flat = true): void {
    if (!this.fling.active || !(dt > 0)) return;
    const now = move(this.fling.step(dt));
    if (now === at || (flat && now <= 0)) this.fling.stop();
  }

  /**
   * The move along the track that settles a bend left inside the fade at `nowMs` (bend.ts `settleDelta`), once nothing
   * holds it, no fling carries it and no input came for SETTLE_IDLE_MS; 0 otherwise.
   */
  settle(nowMs: number, track: number): number {
    if (this.held || this.fling.active || nowMs - this.inputAt <= SETTLE_IDLE_MS) return 0;
    return settleDelta(track);
  }
}

/** What the overlay's touch handling asks of the page and the world (WorldOverlay), so its decisions can be tested. */
export interface TouchHost {
  /** The world is shown. */
  live(): boolean;
  /** Whether the target is on the world's layer. */
  inLayer(target: EventTarget | null): boolean;
  /**
   * Whether an armed page would take this touch over now: exactly what showing the world checks (armed, built, the
   * page's read still fresh), on the page itself, and not in a box that scrolls across (a rail).
   */
  claimable(target: EventTarget | null): boolean;
  /** Show the world for this touch; false when it is refused. */
  show(): boolean;
  grab(): void;
  drag(dy: number, ms: number): void;
  release(ms: number, cancelled: boolean): void;
  /** Scroll the flat page by hand, `dy` px down. */
  scrollBy(dy: number): void;
  /** Carry the flat page on after a release scrolled by hand, at `v` px/s down, decaying as a fling does. */
  flingPage(v: number): void;
  /** Activate what a claimed touch that never left TAP_SLOP was on (its link or button); whether there was one. */
  tap(target: EventTarget | null): boolean;
}

/**
 * One finger on an armed page or a shown world (WorldOverlay): who owns the gesture. Undecided until the finger has
 * gone TAP_SLOP (a tap's jitter never takes over). On an armed page a touch that starts clearly up the screen (twice as
 * far up as across), on a page that would take it over now, is claimed from CLAIM_SLOP: its moves are cancelled from
 * there, under any browser's own scroll slop, so the browser never starts a scroll of its own. At TAP_SLOP a claimed
 * touch still heading up shows the world and drives it; one the world refuses, or that turned across, scrolls the flat
 * page by hand for the rest of the gesture and flings it on at release, so nothing is dropped. A claimed touch that
 * ends inside TAP_SLOP is a tap, activated here (its own click may not come after cancelled moves). A touch that is not
 * claimed is the browser's. Shown, a one-finger gesture that starts on the layer is the world's from TAP_SLOP; once the
 * world has handed back to the flat page mid-gesture, the rest scrolls the flat page by hand. A second finger drops
 * the gesture.
 */
export class TouchTakeover {
  private t: {
    x0: number;
    y0: number;
    x: number;
    y: number;
    target: EventTarget | null;
    /** Who has it: the world, the overlay scrolling the page by hand, the browser, or not decided yet. */
    owner: 'world' | 'hand' | 'browser' | null;
    going: boolean;
    claim: boolean | null;
  } | null = null;
  private readonly velocity = new Velocity();

  constructor(private readonly host: TouchHost) {}

  /** A touch went down: `touches` fingers in all, the first at (x, y) on `target`. */
  start(touches: number, x: number, y: number, target: EventTarget | null, ms: number): void {
    const live = this.host.live();
    if (live) this.host.grab();
    if (touches !== 1) {
      if (this.t?.owner === 'world' && live) this.host.release(ms, true);
      this.t = null;
      return;
    }
    this.velocity.reset();
    this.t = { x0: x, y0: y, x, y, target, owner: live ? (this.host.inLayer(target) ? 'world' : 'browser') : null, going: false, claim: null };
  }

  /** The finger moved; whether to cancel the move (only ever asked where it can be). */
  move(touches: number, x: number, y: number, ms: number, cancelable: boolean): boolean {
    const t = this.t;
    if (!t || touches !== 1) return false;
    if (!t.going) {
      const up = t.y0 - y;
      const across = Math.abs(t.x0 - x);
      const far = Math.hypot(t.x0 - x, t.y0 - y);
      if (t.owner === null && t.claim === null && far >= CLAIM_SLOP) t.claim = cancelable && up > 2 * across && this.host.claimable(t.target);
      if (far < TAP_SLOP) return cancelable && (t.owner === 'world' || t.claim === true);
      t.going = true;
      if (t.owner === null) t.owner = !t.claim ? 'browser' : up > across && cancelable && this.host.show() ? 'world' : 'hand';
    }
    const dy = t.y - y;
    t.x = x;
    t.y = y;
    if (t.owner === 'browser') return false;
    if (t.owner === 'world' && this.host.live()) this.host.drag(dy, ms);
    else {
      this.host.scrollBy(dy);
      this.velocity.add(dy, ms);
    }
    return cancelable;
  }

  /** The finger lifted (or the touch was cancelled); whether to cancel the touchend (a tap activated here). */
  end(ms: number, cancelled: boolean): boolean {
    const t = this.t;
    this.t = null;
    const live = this.host.live();
    // Every touch on a shown world was grabbed: it lets go, and only a gesture it owned and lifted flings on.
    if (live) this.host.release(ms, t?.owner !== 'world' || cancelled);
    if (!t || cancelled) return false;
    if (t.owner === 'hand' || (t.owner === 'world' && !live)) {
      const v = this.velocity.release(ms);
      if (v) this.host.flingPage(v);
      return false;
    }
    return !t.going && t.claim === true && this.host.tap(t.target);
  }
}

/**
 * The flat page carried on after a release scrolled by hand (`TouchTakeover`), decaying as a fling does (`Fling`):
 * one frame at a time until it dies away or is stopped (a new touch). Returns the stop.
 */
export function flingPage(v: number, scrollBy: (dy: number) => void): () => void {
  const fling = new Fling();
  fling.start(v);
  if (!fling.active) return () => {};
  let raf = 0;
  let last = performance.now();
  const frame = (now: number) => {
    const d = fling.step(Math.max(0, now - last) / 1000);
    last = now;
    if (d) scrollBy(d);
    raf = fling.active ? requestAnimationFrame(frame) : 0;
  };
  raf = requestAnimationFrame(frame);
  return () => {
    fling.stop();
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
  };
}
