/**
 * WAITING FOR THE PAGE. The globe changes sides when a page opens, which is when the main thread is busiest: the next
 * page renders, its pictures and lazy parts arrive, and the column turns (lib/orbit-turn.ts). A move begun then showed
 * its first frames, stood still for the rest of the render and jumped on (owner, 2026-12-27: "the animation starts then
 * stutters before continuing"; a quarter of a second in Firefox). So a move is drawn at its first frame, which is the
 * picture the page already had, and held there until the turn is over and frames come steadily.
 *
 * COST: one timestamp a frame while something waits, `LIMIT` ms at the most; nothing otherwise.
 */

/** Frames in a row that must come on time. */
const STEADY = 3;
/** A frame on time, ms: up to two at 60Hz. */
const ON_TIME = 36;
/** The longest wait, ms: on a machine that is never steady the move is made anyway. */
const LIMIT = 900;

const waiting = new Set<() => void>();
let began = 0;
let last = 0;
let steady = 0;

function turning(): boolean {
  try {
    return document.documentElement.matches(':active-view-transition');
  } catch {
    // A browser without the selector has no turn to wait for.
    return false;
  }
}

function look(now: number): void {
  steady = last > 0 && now - last <= ON_TIME && !turning() ? steady + 1 : 0;
  last = now;
  if (steady < STEADY && now - began < LIMIT) {
    requestAnimationFrame(look);
    return;
  }
  const ready = [...waiting];
  waiting.clear();
  for (const go of ready) go();
}

/** Runs `go` once the page has settled, with everything else that waits, in one frame. */
export function whenCalm(go: () => void): void {
  if (waiting.size === 0) {
    began = performance.now();
    last = 0;
    steady = 0;
    requestAnimationFrame(look);
  }
  waiting.add(go);
}

/** Holds a move at its first frame until the page has settled. One that is cancelled or landed meanwhile stays so. */
export function holdUntilCalm(move: Animation): void {
  move.pause();
  whenCalm(() => {
    if (move.playState === 'paused') move.play();
  });
}
