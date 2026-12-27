/** The shell's one move (`components/shell/slide.ts`): from where a thing was, on transform and opacity, turned round
 *  from where it is on screen. */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { goOut, slideFrom, slidOffset } from '../slide';

interface Move {
  frames: Keyframe[];
  options: KeyframeAnimationOptions;
  playState: string;
  cancel: () => void;
}

/** An element that only records what it is asked to play. */
function thing() {
  const moves: Move[] = [];
  const animate = (frames: Keyframe[], options: KeyframeAnimationOptions) => {
    const move = { frames, options, playState: 'running', cancel: vi.fn() };
    moves.push(move);
    return move;
  };
  return { el: { animate } as unknown as Element, moves };
}

const read = vi.fn(() => ({ transform: 'none' }));
beforeEach(() => vi.stubGlobal('getComputedStyle', read));
afterEach(() => {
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
