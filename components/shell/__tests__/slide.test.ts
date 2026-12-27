/** The shell's one move (`components/shell/slide.ts`): from where a thing was, on transform and opacity, turned round
 *  from where it is on screen. */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { goOut, slideFrom, slidOffset } from '../slide';

interface Move {
  frames: Keyframe[];
  options: KeyframeAnimationOptions;
  playState: string;
  cancel: () => void;
  pause: () => void;
  play: () => void;
}

/** An element that only records what it is asked to play. */
function thing() {
  const moves: Move[] = [];
  const animate = (frames: Keyframe[], options: KeyframeAnimationOptions) => {
    const move: Move = {
      frames,
      options,
      playState: 'running',
      cancel: vi.fn(() => void (move.playState = 'idle')),
      pause: vi.fn(() => void (move.playState = 'paused')),
      play: vi.fn(() => void (move.playState = 'running')),
    };
    moves.push(move);
    return move;
  };
  return { el: { animate } as unknown as Element, moves };
}

const read = vi.fn(() => ({ transform: 'none' }));
let frames: FrameRequestCallback[] = [];
let clock = 0;
/** Draws the next frame, `ms` after the last. */
const draw = (ms: number) => {
  clock += ms;
  for (const frame of frames.splice(0)) frame(clock);
};
beforeEach(() => {
  frames = [];
  clock = 1000;
  vi.stubGlobal('getComputedStyle', read);
  vi.stubGlobal('requestAnimationFrame', (frame: FrameRequestCallback) => frames.push(frame));
  vi.stubGlobal('document', { documentElement: { matches: () => turning } });
  vi.spyOn(performance, 'now').mockImplementation(() => clock);
});
let turning = false;
afterEach(() => {
  // Whatever still waits is let go, so the next test starts with nothing held.
  turning = false;
  for (let i = 0; i < 6; i++) draw(16);
  vi.restoreAllMocks();
  read.mockClear();
  vi.unstubAllGlobals();
});

describe('slide', () => {
  it('starts where the thing was and ends at rest, on transform only', () => {
    const { el, moves } = thing();
    slideFrom(el, -120);
    expect(moves[0]!.frames).toEqual([{ transform: 'translateY(-120px)' }, { transform: 'none' }]);
  });

  it('holds a thing that waits at its start, so it is never seen in its new place first', () => {
    const { el, moves } = thing();
    slideFrom(el, 40, { wait: 200 });
    expect(moves[0]!.options.delay).toBeGreaterThan(0);
    expect(moves[0]!.options.fill).toBe('backwards');
  });

  it('takes the place of the move the thing was making', () => {
    const { el, moves } = thing();
    slideFrom(el, 40);
    slideFrom(el, 10);
    expect(moves[0]!.cancel).toHaveBeenCalled();
  });

  it('shows a row that is already hidden until it has faded', () => {
    const { el, moves } = thing();
    goOut(el, 0);
    for (const frame of moves[0]!.frames) expect(frame.visibility).toBe('visible');
  });

  it('reads no style for a thing that is not moving', () => {
    const { el } = thing();
    expect(slidOffset(el)).toBe(0);
    expect(read).not.toHaveBeenCalled();
    slideFrom(el, 40);
    slidOffset(el);
    expect(read).toHaveBeenCalledOnce();
  });
});

describe('a move made while a page opens', () => {
  it('stands at its first frame until frames come steadily, then plays', () => {
    const { el, moves } = thing();
    slideFrom(el, 40);
    draw(16);
    draw(16);
    draw(250); // The next page's render.
    draw(16);
    draw(16);
    expect(moves[0]!.play).not.toHaveBeenCalled();
    draw(16);
    expect(moves[0]!.play).toHaveBeenCalledOnce();
  });

  it('waits for the turn between pages, but never for good', () => {
    const { el, moves } = thing();
    turning = true;
    slideFrom(el, 40);
    for (let i = 0; i < 40; i++) draw(16);
    expect(moves[0]!.play).not.toHaveBeenCalled();
    for (let i = 0; i < 20; i++) draw(16);
    expect(moves[0]!.play).toHaveBeenCalledOnce();
  });

  it('leaves a move alone that was taken over while it waited', () => {
    const { el, moves } = thing();
    slideFrom(el, 40);
    slideFrom(el, 10);
    for (let i = 0; i < 6; i++) draw(16);
    expect(moves[0]!.play).not.toHaveBeenCalled();
    expect(moves[1]!.play).toHaveBeenCalledOnce();
  });
});
