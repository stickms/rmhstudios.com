/**
 * The dusk between Explore and every other page (lib/orbit-dusk.ts): the layer is over the page before the router
 * commits and lifts after, whatever the commit does, and leaves nothing behind.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

interface FakeLayer {
  style: Record<string, string>;
  dataset: Record<string, string>;
  fades: { to: number; duration: number; delay?: number; end: () => void }[];
  gone: boolean;
}

function page({ shell = true, hidden = false } = {}) {
  const log: string[] = [];
  const layers: FakeLayer[] = [];
  const card = new Map<string, string>();
  const stem = {
    style: {
      setProperty: (k: string, v: string) => void (card.set(k, v), log.push('stem up')),
      removeProperty: (k: string) => void card.delete(k),
    },
  };
  const parent = (name: string) => ({ append: () => void log.push(`layer in ${name}`) });
  // The phone's bar is 56px tall, above the frame.
  const frame = { offsetTop: 56, parentElement: parent('shell') };
  vi.stubGlobal('document', {
    hidden,
    body: parent('body'),
    documentElement: { getAttribute: () => null },
    querySelector: (sel: string) => (!shell ? null : sel.includes('.site-sidebar__inner') ? stem : frame),
    createElement: () => {
      const layer: FakeLayer & Record<string, unknown> = {
        style: {},
        dataset: {},
        fades: [],
        gone: false,
        setAttribute: () => {},
        remove: () => void (layer.gone = true),
        animate: ({ opacity }: { opacity: number[] }, opts: { duration: number; delay?: number }) => {
          let end = () => {};
          const finished = new Promise<void>((resolve) => (end = resolve));
          layer.fades.push({ to: opacity[1]!, duration: opts.duration, delay: opts.delay, end });
          log.push(opacity[1] ? 'rise' : 'lift');
          return { finished };
        },
      };
      layers.push(layer);
      return layer;
    },
  });
  vi.stubGlobal('window', { scrollY: 300 });
  vi.stubGlobal('requestAnimationFrame', (fn: () => void) => setTimeout(fn, 16));
  return { log, layers, card };
}

describe('the dusk', () => {
  let dusk: typeof import('@/lib/orbit-dusk');
  beforeEach(async () => {
    vi.useFakeTimers();
    vi.resetModules();
    dusk = await import('@/lib/orbit-dusk');
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('raises the stem, paints, raises the layer, commits under it, lifts it and puts the stem back', async () => {
    const { log, layers, card } = page();
    const done = dusk.throughDusk(async () => void log.push(`commit, up=${dusk.duskIsUp()}`));
    expect(log).toEqual(['stem up']);
    await vi.advanceTimersByTimeAsync(1000);
    await done;
    expect(log.filter((l) => l !== 'stem up')).toEqual(['layer in shell', 'rise', 'commit, up=true', 'lift']);
    expect(layers[0]?.style.background).toBe('var(--nebula-deep-3)');
    expect(layers[0]?.style.insetBlockStart).toBe('56px');
    expect(card.get('z-index')).toBe('4');
    layers[0]?.fades[1]?.end();
    await vi.advanceTimersByTimeAsync(0);
    expect(layers[0]?.gone).toBe(true);
    expect(card.size).toBe(0);
    expect(dusk.duskIsUp()).toBe(false);
  });

  it('commits at once under a layer the leaving page has already raised, in the black hole’s colour', async () => {
    const { log, layers } = page();
    dusk.raiseDusk('hole', 180, 180);
    await dusk.throughDusk(async () => void log.push('commit'));
    expect(layers).toHaveLength(1);
    expect(layers[0]?.style.background).toBe('var(--nebula-hole)');
    expect(layers[0]?.fades[0]).toMatchObject({ to: 1, duration: 180, delay: 180 });
    await vi.advanceTimersByTimeAsync(100);
    expect(log.slice(-2)).toEqual(['commit', 'lift']);
  });

  it('lifts when the commit fails, and when no commit ever comes', async () => {
    const { layers } = page();
    const failed = expect(dusk.throughDusk(() => Promise.reject(new Error('no page')))).rejects.toThrow('no page');
    await vi.advanceTimersByTimeAsync(1000);
    await failed;
    expect(dusk.duskIsUp()).toBe(false);
    dusk.raiseDusk('hole', 180);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(layers.map((l) => l.fades.at(-1)?.to)).toEqual([0, 0]);
    expect(dusk.duskIsUp()).toBe(false);
  });

  it('covers the whole window, down to its foot, where there is no stem', async () => {
    const { log, layers } = page({ shell: false });
    const done = dusk.throughDusk(async () => {});
    await vi.advanceTimersByTimeAsync(1000);
    await done;
    expect(log[0]).toBe('layer in body');
    expect(layers[0]?.style.blockSize).toBe('calc(300px + 100lvh)');
  });

  it('only commits in a hidden tab', async () => {
    const { log } = page({ hidden: true });
    await dusk.throughDusk(async () => void log.push('commit'));
    expect(log).toEqual(['commit']);
  });
});
