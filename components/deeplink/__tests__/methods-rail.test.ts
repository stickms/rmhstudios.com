// @vitest-environment node
/**
 * The Methods stage rail: on a wide screen the stage at the middle of the viewport carries `aria-current="step"` (and
 * only that one), the first stage carries it before anything scrolls, and everything is cleared when the page unmounts.
 * On a phone nothing is armed. The suite has no DOM, so `useEffect` runs at once and the board, the observer and
 * `matchMedia` are small fakes (the same approach as components/reading/__tests__/margin-island.test.tsx).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const effects = vi.hoisted(() => ({ cleanups: [] as (() => void)[] }));
vi.mock('react', async (importOriginal) => {
  const real = await importOriginal<typeof import('react')>();
  return {
    ...real,
    useEffect: (fn: () => void | (() => void)) => {
      const c = fn();
      if (typeof c === 'function') effects.cleanups.push(c);
    },
  };
});
vi.mock('react-i18next', () => ({ useTranslation: () => ({ t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k, i18n: { language: 'en' } }) }));
vi.mock('@tanstack/react-router', () => ({ Link: () => null }));

const { useStageRail } = await import('../pages/MethodsPage');
/** The hook, called outside a component: `useEffect` is stubbed to run at once, so it is a plain function here. */
const armRail: (board: { current: unknown }) => void = useStageRail as never;

class FakeStage {
  attrs = new Map<string, string>();
  dataset: Record<string, string> = {};
  constructor(n: number) {
    this.dataset.stage = String(n);
  }
  setAttribute(k: string, v: string) {
    this.attrs.set(k, v);
  }
  removeAttribute(k: string) {
    this.attrs.delete(k);
  }
}

let observed: { callback: (e: { target: FakeStage; isIntersecting: boolean }[]) => void; targets: FakeStage[]; disconnected: boolean };

function mount(wide: boolean, still = false) {
  observed = { callback: () => {}, targets: [], disconnected: false };
  // Every other query answers true, so a stray read of the system's reduced-motion preference would show here.
  vi.stubGlobal('window', { matchMedia: (q: string) => ({ matches: q.includes('min-width') ? wide : true }) });
  vi.stubGlobal('document', {
    documentElement: { getAttribute: (n: string) => (n === 'data-jelly-motion' && still ? 'still' : null) },
  });
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(cb: typeof observed.callback) {
        observed.callback = cb;
      }
      observe(el: FakeStage) {
        observed.targets.push(el);
      }
      disconnect() {
        observed.disconnected = true;
      }
    },
  );
  const stages = [1, 2, 3, 4, 5, 6].map((n) => new FakeStage(n));
  const board = { dataset: { stage: '6' } as Record<string, string>, querySelectorAll: () => stages };
  armRail({ current: board });
  const current = () => stages.filter((s) => s.attrs.get('aria-current') === 'step').map((s) => s.dataset.stage);
  return { stages, board, current };
}

beforeEach(() => {
  effects.cleanups.length = 0;
});
afterEach(() => vi.unstubAllGlobals());

describe('the Methods stage rail', () => {
  it('marks the first stage as the current step before anything scrolls', () => {
    const { current, board } = mount(true);
    expect(current()).toEqual(['1']);
    expect(board.dataset.armed).toBe('true');
    expect(board.dataset.stage).toBe('1');
  });

  it('moves aria-current to the stage that crosses the middle, and only one carries it', () => {
    const { stages, current, board } = mount(true);
    observed.callback([{ target: stages[2]!, isIntersecting: true }]);
    expect(current()).toEqual(['3']);
    expect(board.dataset.stage).toBe('3');
    observed.callback([{ target: stages[4]!, isIntersecting: true }]);
    expect(current()).toEqual(['5']);
    // A stage leaving the band changes nothing.
    observed.callback([{ target: stages[4]!, isIntersecting: false }]);
    expect(current()).toEqual(['5']);
  });

  it('clears aria-current and disarms the board when the page unmounts', () => {
    const { current, board } = mount(true);
    effects.cleanups.forEach((c) => c());
    expect(current()).toEqual([]);
    expect(observed.disconnected).toBe(true);
    expect(board.dataset.armed).toBeUndefined();
    expect(board.dataset.stage).toBe('6');
  });

  it('arms nothing on a phone: no observer, no aria-current', () => {
    const { current, board } = mount(false);
    expect(current()).toEqual([]);
    expect(observed.targets).toHaveLength(0);
    expect(board.dataset.armed).toBeUndefined();
  });

  it('shows every stage at once under the Still setting', () => {
    const { stages } = mount(true, true);
    expect(stages.every((s) => s.dataset.seen === 'true')).toBe(true);
  });
});
