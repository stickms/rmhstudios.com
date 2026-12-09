/**
 * The pointer's reaction, three-free and DOM-free so the tests can run it: how far the pull reaches, how the eased
 * pointer follows the real one, and when the influence lets go. The controller feeds it every frame; the CSS gradient's
 * follower (still.ts) uses the same numbers.
 */

/** The pull reaches this share of the viewport's width, with a floor so a narrow window still has a visible reach. */
export const REACH = 0.33;
export const REACH_MIN = 240;
/** The influence lets go this long after the pointer's last move (ms). */
export const HOLD = 2500;

export interface PointerState {
  /** Eased position, viewport px. */
  x: number;
  y: number;
  /** Eased strength, 0..1. */
  pull: number;
}

export interface PointerSample {
  /** The real position, viewport px; negative when there has been none. */
  x: number;
  y: number;
  /** performance.now() of its last move. */
  at: number;
  /** The pointer left the window. */
  gone: boolean;
}

export const reachPx = (vw: number) => Math.max(REACH_MIN, vw * REACH);

export function easeTo(cur: number, target: number, dt: number, tau: number): number {
  return cur + (target - cur) * (1 - Math.exp(-dt / tau));
}

/** Whether the pointer should be pulling at `now`. */
export function pointerWants(s: PointerSample, now: number): boolean {
  return s.at > 0 && s.x >= 0 && !s.gone && now - s.at < HOLD;
}

/**
 * One step of the follow: the position eases after the pointer (it jumps there when the pull starts from nothing, so a
 * fresh move never sweeps in from where the pointer was last); the strength rises quickly and falls slowly.
 */
export function stepPointer(state: PointerState, s: PointerSample, now: number, dt: number): PointerState {
  const want = pointerWants(s, now);
  if (!want && state.pull < 0.002) return state.pull === 0 ? state : { ...state, pull: 0 };
  const fresh = want && state.pull < 0.02;
  const x = fresh ? s.x : want ? easeTo(state.x, s.x, dt, 0.1) : state.x;
  const y = fresh ? s.y : want ? easeTo(state.y, s.y, dt, 0.1) : state.y;
  const pull = easeTo(state.pull, want ? 1 : 0, dt, want ? 0.25 : 0.6);
  return { x, y, pull };
}

/** True while the eased state still differs from where it is heading (the frame loop must not throttle). */
export function pointerSettling(state: PointerState, s: PointerSample, now: number): boolean {
  const want = pointerWants(s, now);
  if (!want) return state.pull > 0.002;
  return state.pull < 0.998 || Math.abs(state.x - s.x) > 0.5 || Math.abs(state.y - s.y) > 0.5;
}
