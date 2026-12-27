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

function page({ shell = true, hidden = false, stem = true, rtl = false } = {}) {
  const log: string[] = [];
  const layers: FakeLayer[] = [];
  const parent = (name: string) => ({ append: () => void log.push(`layer in ${name}`) });
  // The stem's card, 208px wide and 16px in from the page's start edge. The page is 1270px wide in a window of 1280px:
  // the rest is kept for the scrollbar.
  const left = rtl ? 1046 : 16;
  // What is drawn of the card ends above its foot while the globe is away, and grows when the globe comes home.
  const sheet = { offsetHeight: 600 };
  let grow = () => {};
  const card = {
    querySelector: () => sheet,
    getBoundingClientRect: () => ({ left, right: left + 208, width: stem ? 208 : 0, height: 868 }),
    after: () => void log.push('layer round the card'),
  };
  // The phone's bar is 56px tall, above the frame.
  const frame = {
    offsetTop: 56,
    parentElement: parent('shell'),
    querySelector: () => card,
    getBoundingClientRect: () => ({ left: 0, right: 1270 }),
  };
  vi.stubGlobal('getComputedStyle', (el: unknown) => ({ borderRadius: el === sheet ? '26px' : '0px' }));
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(run: () => void) {
        grow = run;
      }
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal('document', {
    hidden,
    body: parent('body'),
    documentElement: { clientWidth: 1280, getAttribute: (k: string) => (k === 'dir' && rtl ? 'rtl' : null) },
    querySelector: () => (shell ? frame : null),
    createElement: () => {
      const layer: FakeLayer & Record<string, unknown> = {
        style: {},
        dataset: {},
        fades: [],
        gone: false,
        isConnected: true,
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
  const growTo = (height: number) => {
    sheet.offsetHeight = height;
    grow();
  };
  return { log, layers, growTo };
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

  it('raises the layer round the stem, commits under it, lifts it and takes it away', async () => {
    const { log, layers, growTo } = page();
    const done = dusk.throughDusk(async () => void log.push(`commit, up=${dusk.duskIsUp()}`));
    await vi.advanceTimersByTimeAsync(1000);
    await done;
    expect(log).toEqual(['layer in shell', 'layer round the card', 'rise', 'rise', 'commit, up=true', 'lift', 'lift']);
    const [over, round] = layers;
    // One box from 16px past the card to the window's far edge, one round the card with the card's shape left out.
    expect(over?.style).toMatchObject({
      insetInlineStart: '240px',
      insetBlockStart: '56px',
      background: 'var(--nebula-deep-3)',
    });
    expect(round?.style).toMatchObject({ background: 'none', clipPath: 'inset(-16px -16px -16px -16px)' });
    expect(round?.style.boxShadow).toContain('var(--nebula-deep-3)');
    // The hole is the drawn sheet's, not the card's whole box, and follows it as it grows.
    expect(round?.style).toMatchObject({ blockSize: '600px', marginBlockStart: '-868px', borderRadius: '26px' });
    growTo(868);
    expect(round?.style.blockSize).toBe('868px');
    for (const layer of layers) layer.fades[1]?.end();
    await vi.advanceTimersByTimeAsync(0);
    expect(layers.map((l) => l.gone)).toEqual([true, true]);
    expect(dusk.duskIsUp()).toBe(false);
  });

  it('mirrors in Arabic, and is one box where no stem is displayed', () => {
    const arabic = page({ rtl: true });
    dusk.raiseDusk('dusk', 100);
    expect(arabic.layers[0]?.style.insetInlineStart).toBe('240px');
    dusk.liftDusk();
    const phone = page({ stem: false });
    dusk.raiseDusk('dusk', 100);
    expect(phone.log).toEqual(['layer in shell', 'rise']);
    expect(phone.layers[0]?.style.insetInlineStart).toBe('0px');
    dusk.liftDusk();
  });

  it('commits at once under a layer the leaving page has already raised, in the black hole’s colour', async () => {
    const { log, layers } = page({ stem: false });
    dusk.raiseDusk('hole', 180, 180);
    await dusk.throughDusk(async () => void log.push('commit'));
    expect(layers).toHaveLength(1);
    expect(layers[0]?.style.background).toBe('var(--nebula-hole)');
    expect(layers[0]?.fades[0]).toMatchObject({ to: 1, duration: 180, delay: 180 });
    await vi.advanceTimersByTimeAsync(100);
    expect(log.slice(-2)).toEqual(['commit', 'lift']);
  });

  it('lifts when the commit fails, and when no commit ever comes', async () => {
    const { layers } = page({ stem: false });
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
