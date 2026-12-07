// @vitest-environment node
/**
 * The engine's loop, driven through `createWorld` itself (components/world/engine.ts) with a stand-in renderer and a
 * clock of our own: the browser's frames, idle callbacks and time are stepped by hand. The rest stop (docs/world.md
 * "At rest"), the settle out of the fade, a click after a scroll, the pixel ratio's steps and a frame that throws.
 */
import * as THREE from 'three';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SETTLE_FRAMES, SLOW_RUN } from '../budget';
import type { World, WorldOptions } from '../engine';
import type { WorldPage } from '../page';

const W = 1280;
const H = 800;

/** Everything the engine reaches for in a browser, as small as it can be. */
class Env {
  now = 1000;
  private rafs = new Map<number, (t: number) => void>();
  private idles: (() => void)[] = [];
  private seq = 0;
  /** What happened, in order: frames starting, pixel ratio steps, draws. */
  log: string[] = [];
  /** How long each draw takes on the clock (ms). */
  drawMs = 1;
  /** What the GPU says of each frame's fence (`clientWaitSync`): 'signalled' or 'late'; none: no fences at all. */
  fence: 'signalled' | 'late' | 'none' = 'none';
  /** With the timer extension: how long the GPU takes over each frame's drawing (ms), read back the next frame. */
  timerMs: number | null = null;
  /** The last camera drawn with. */
  camera: THREE.PerspectiveCamera | null = null;
  ratio = 1;
  private listeners = new Map<string, Set<(ev: unknown) => void>>();

  on(type: string, fn: (ev: unknown) => void) {
    if (!this.listeners.has(type)) this.listeners.set(type, new Set());
    this.listeners.get(type)!.add(fn);
  }
  off(type: string, fn: (ev: unknown) => void) {
    this.listeners.get(type)?.delete(fn);
  }
  emit(type: string, ev: unknown) {
    for (const fn of this.listeners.get(type) ?? []) fn(ev);
  }
  get pending() {
    return this.rafs.size;
  }

  install() {
    const ctx2d = () => {
      const store: Record<string, unknown> = {};
      return new Proxy(store, {
        get(target, key: string) {
          if (key in target) return target[key];
          if (key === 'measureText')
            return (s: string) => ({ width: s.length * 8, actualBoundingBoxAscent: 11, actualBoundingBoxDescent: 3, fontBoundingBoxAscent: 12, fontBoundingBoxDescent: 4 });
          if (key === 'getImageData') return () => ({ data: new Uint8ClampedArray([250, 250, 250, 255]) });
          if (key === 'createLinearGradient' || key === 'createRadialGradient') return () => ({ addColorStop() {} });
          if (key === 'getTransform') return () => ({ a: 1, d: 1 });
          return () => {};
        },
        set(target, key: string, value) {
          target[key] = value;
          return true;
        },
      });
    };
    const element = (w = 0, h = 0) => ({
      width: w,
      height: h,
      clientWidth: w,
      clientHeight: h,
      style: { setProperty() {}, removeProperty() {} },
      getContext: (kind: string) => (kind === '2d' ? ctx2d() : null),
      getBoundingClientRect: () => ({ left: 0, top: 0, right: w, bottom: h, width: w, height: h }),
      addEventListener: (type: string, fn: (ev: unknown) => void) => this.on(`canvas:${type}`, fn),
      removeEventListener: (type: string, fn: (ev: unknown) => void) => this.off(`canvas:${type}`, fn),
      contains: () => true,
      closest: () => null,
    });
    const doc = {
      hidden: false,
      documentElement: { dir: 'ltr', classList: { contains: () => false } },
      createElement: () => element(),
      addEventListener() {},
      removeEventListener() {},
      querySelector: () => null,
    };
    const win = {
      devicePixelRatio: this.ratio,
      innerWidth: W,
      innerHeight: H,
      setTimeout: (fn: () => void) => {
        this.idles.push(fn);
        return this.idles.length;
      },
      clearTimeout() {},
      addEventListener: (type: string, fn: (ev: unknown) => void) => this.on(`window:${type}`, fn),
      removeEventListener: (type: string, fn: (ev: unknown) => void) => this.off(`window:${type}`, fn),
    };
    vi.stubGlobal('window', win);
    vi.stubGlobal('document', doc);
    vi.stubGlobal('performance', { now: () => this.now });
    vi.stubGlobal('requestAnimationFrame', (fn: (t: number) => void) => {
      const id = ++this.seq;
      this.rafs.set(id, fn);
      return id;
    });
    vi.stubGlobal('cancelAnimationFrame', (id: number) => this.rafs.delete(id));
    vi.stubGlobal('requestIdleCallback', (fn: () => void) => {
      this.idles.push(fn);
      return this.idles.length;
    });
    vi.stubGlobal('cancelIdleCallback', () => {});
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
    vi.stubGlobal('getComputedStyle', () => ({ getPropertyValue: () => '', backgroundColor: 'rgb(250,250,250)', color: 'rgb(20,20,20)' }));
    vi.stubGlobal(
      'MutationObserver',
      class {
        observe() {}
        disconnect() {}
      },
    );
    vi.stubGlobal(
      'Image',
      class {
        decode = () => Promise.resolve();
        addEventListener() {}
      },
    );
    return { canvas: element(W, H), ink: element(W, H), host: element(W, H) };
  }

  /** The stand-in renderer: draws take `drawMs` on the clock; the GL context has fences only when `fence` says so. */
  renderer() {
    const gl = {
      SYNC_GPU_COMMANDS_COMPLETE: 1,
      TIMEOUT_EXPIRED: 2,
      ALREADY_SIGNALED: 3,
      QUERY_RESULT_AVAILABLE: 10,
      QUERY_RESULT: 11,
      getExtension: (name: string) => (name === 'EXT_disjoint_timer_query_webgl2' && this.timerMs !== null ? { TIME_ELAPSED_EXT: 1, GPU_DISJOINT_EXT: 2 } : null),
      createQuery: () => ({}),
      beginQuery() {},
      endQuery() {},
      deleteQuery() {},
      getQueryParameter: (_q: unknown, p: number) => (p === 10 ? true : (this.timerMs ?? 0) * 1e6),
      getParameter: () => false,
      isContextLost: () => false,
      ...(this.fence === 'none'
        ? {}
        : {
            fenceSync: () => ({}),
            deleteSync() {},
            clientWaitSync: () => (this.fence === 'late' ? 2 : 3),
          }),
    };
    return {
      capabilities: { maxTextureSize: 8192, getMaxAnisotropy: () => 1 },
      outputColorSpace: '',
      getContext: () => gl,
      getPixelRatio: () => this.ratio,
      setPixelRatio: (r: number) => {
        if (r !== this.ratio) this.log.push(`ratio ${r}`);
        this.ratio = r;
      },
      setSize() {},
      getSize: (v: THREE.Vector2) => v.set(W, H),
      getDrawingBufferSize: (v: THREE.Vector2) => v.set(W * this.ratio, H * this.ratio),
      render: (scene: THREE.Scene, camera: THREE.PerspectiveCamera) => {
        this.camera = camera;
        scene.updateMatrixWorld();
        camera.updateMatrixWorld();
        this.now += this.drawMs;
        this.log.push('draw');
      },
      initTexture() {},
      compileAsync: () => Promise.resolve(),
      dispose() {},
    } as unknown as THREE.WebGLRenderer;
  }

  /** Runs idle work until there is none. */
  async settle() {
    for (let i = 0; i < 2000 && this.idles.length; i++) {
      this.idles.shift()!();
      await Promise.resolve();
    }
    await new Promise((r) => setTimeout(r, 0));
  }

  /** One display frame `ms` after the last: the clock moves on, and the frame asked for runs. */
  frame(ms = 1000 / 60) {
    this.now += ms;
    const due = [...this.rafs];
    this.rafs.clear();
    for (const [, fn] of due) fn(this.now);
  }

  /** Frames until the loop stops, at most `limit` ms of them; how long it ran (ms), or Infinity if it never stopped. */
  untilStopped(limit = 5000, ms = 1000 / 60) {
    const from = this.now;
    while (this.pending > 0) {
      if (this.now - from > limit) return Infinity;
      this.frame(ms);
    }
    return this.now - from;
  }
}

/** A column of 30 posts, 140px tall with 20px between, each a link. */
const page = (): WorldPage => ({
  width: 600,
  left: 340,
  length: 30 * 160 + 400,
  title: 'Feed',
  sections: [],
  view: H / 2,
  blocks: Array.from({ length: 30 }, (_, i) => ({
    id: i,
    kind: 'link' as const,
    x: 0,
    y: 200 + i * 160,
    w: 600,
    h: 140,
    title: `Author ${i}`,
    meta: '@author · 1h',
    body: 'A post of a few words, enough for a line or two on its tile.',
    lines: 2,
    words: 12,
    href: `/p/${i}`,
    key: `p${i}`,
  })),
});

let env: Env;
let els: ReturnType<Env['install']>;
let world: World | null = null;
const links: string[] = [];
const flats: number[] = [];

async function open(opts: Partial<WorldOptions> = {}): Promise<World> {
  els = env.install();
  const { createWorld } = await import('../engine');
  world = createWorld({
    ...els,
    canvas: els.canvas as unknown as HTMLCanvasElement,
    ink: els.ink as unknown as HTMLCanvasElement,
    host: els.host as unknown as HTMLElement,
    renderer: env.renderer(),
    page: page(),
    seed: 7,
    onState() {},
    onLink: (href) => links.push(href),
    onFlat: (row) => flats.push(row),
    onFrame: () => {
      env.log.push('frame');
      return false;
    },
    ...opts,
  });
  await env.settle();
  await world.ready;
  return world;
}

beforeEach(() => {
  env = new Env();
  links.length = 0;
  flats.length = 0;
});
afterEach(() => {
  world?.dispose();
  world = null;
  vi.unstubAllGlobals();
});

describe('the loop at rest', () => {
  it('a partly bent world (one wheel notch) stops its loop within about a second and a half', async () => {
    const w = await open();
    expect(w.take(H / 2)).toBe(true);
    w.scroll(100, false);
    // The bend springs to a fifth and stays there; the loop stops about a second after (`REST_S`), the decor eased out.
    const ran = env.untilStopped();
    expect(ran).toBeLessThan(2500);
    // Still bent (not handed back to the flat page), and nothing asked for.
    expect(flats).toEqual([]);
    expect(env.pending).toBe(0);
  });

  it('a scroll wakes a stopped loop, and it stops again once at rest', async () => {
    const w = await open();
    w.take(H / 2);
    w.scroll(600, false);
    expect(env.untilStopped()).toBeLessThan(5000);
    w.scroll(100, false);
    expect(env.pending).toBe(1);
    expect(env.untilStopped()).toBeLessThan(3000);
  });

  it('a reader who stops inside the fade is settled back to the flat page (the settle runs through the engine)', async () => {
    const w = await open();
    w.take(H / 2);
    w.scroll(10, true);
    expect(env.untilStopped()).toBeLessThan(5000);
    expect(flats.length).toBe(1);
  });

  it('past half the fade it settles on into the bend, and rests there', async () => {
    const w = await open();
    w.take(H / 2);
    w.scroll(25, true);
    expect(env.untilStopped()).toBeLessThan(5000);
    expect(flats).toEqual([]);
  });

  it('keeps running while the overlay is still settling the flat page', async () => {
    let settling = true;
    const w = await open({ onFrame: () => settling });
    w.take(H / 2);
    w.scroll(600, false);
    expect(env.untilStopped(4000)).toBe(Infinity);
    settling = false;
    expect(env.untilStopped()).toBeLessThan(3000);
  });

  it('a frame that throws leaves the loop stopped, and the next input wakes it', async () => {
    let boom = false;
    const w = await open({
      onFrame: () => {
        if (boom) {
          boom = false;
          throw new Error('boom');
        }
        return false;
      },
    });
    w.take(H / 2);
    boom = true;
    expect(() => env.frame()).toThrow('boom');
    expect(env.pending).toBe(0);
    w.scroll(100, false);
    expect(env.pending).toBe(1);
    expect(env.untilStopped()).toBeLessThan(5000);
  });
});

describe('a click on a tile', () => {
  /** Clicks (down and up, without moving) at points down the column's middle, until one follows a link. */
  const sweep = (pointerType: string) => {
    for (let y = 120; y < H - 40; y += 40) {
      const ev = { isPrimary: true, pointerId: 1, pointerType, clientX: W / 2, clientY: y, timeStamp: env.now, target: els.canvas };
      env.emit('canvas:pointerdown', ev);
      env.emit('window:pointerup', ev);
      if (links.length) return;
    }
  };

  it('a touch that catches a wheel scroll still gliding only stops it; a mouse click then follows', async () => {
    const w = await open();
    w.take(H / 2);
    w.scroll(600, false);
    expect(env.untilStopped()).toBeLessThan(5000);
    // One more notch: the page glides on for most of a second.
    w.scroll(400, false);
    env.frame();
    env.frame();
    sweep('touch');
    expect(links).toEqual([]);
    sweep('mouse');
    expect(links.length).toBe(1);
  });
});

describe('the pixel ratio', () => {
  it('steps down after a run of frames whose work runs long, at the start of a frame, before it draws', async () => {
    env.ratio = 1.75;
    const w = await open();
    w.take(H / 2);
    w.scroll(5000, false);
    env.drawMs = 40;
    for (let i = 0; i < SETTLE_FRAMES + SLOW_RUN + 5; i++) env.frame();
    const at = env.log.indexOf('ratio 1.5');
    expect(at).toBeGreaterThan(0);
    // The frame that steps begins, steps, then draws: no frame is drawn and then cleared by the resize.
    expect(env.log.slice(at - 1, at + 2)).toEqual(['frame', 'ratio 1.5', 'draw']);
  });

  it('never steps for a loop held at 30 Hz whose frames are light', async () => {
    env.ratio = 1.75;
    const w = await open();
    w.take(H / 2);
    w.scroll(20000, false);
    for (let i = 0; i < 200; i++) env.frame(1000 / 30);
    expect(env.log.filter((x) => x.startsWith('ratio'))).toEqual([]);
  });

  it('steps when the GPU lags behind the frames (a fence not reached by the next frame), however light the work', async () => {
    env.ratio = 1.75;
    env.fence = 'late';
    const w = await open();
    w.take(H / 2);
    w.scroll(20000, false);
    for (let i = 0; i < SETTLE_FRAMES + SLOW_RUN + 5; i++) env.frame();
    expect(env.log).toContain('ratio 1.5');
  });

  it('does not step while the GPU keeps up', async () => {
    env.ratio = 1.75;
    env.fence = 'signalled';
    const w = await open();
    w.take(H / 2);
    w.scroll(20000, false);
    for (let i = 0; i < SETTLE_FRAMES + SLOW_RUN + 5; i++) env.frame();
    expect(env.log.filter((x) => x.startsWith('ratio'))).toEqual([]);
  });
});

describe('the timer path through the engine', () => {
  it("steps down when the GPU times each frame's drawing over SLOW_FRAME_MS, however light the work", async () => {
    env.ratio = 1.75;
    env.timerMs = 40;
    const w = await open();
    w.take(H / 2);
    w.scroll(20000, false);
    for (let i = 0; i < SETTLE_FRAMES + SLOW_RUN + 5; i++) env.frame();
    expect(env.log).toContain('ratio 1.5');
  });
  it('does not step while the GPU times each frame well under it', async () => {
    env.ratio = 1.75;
    env.timerMs = 8;
    const w = await open();
    w.take(H / 2);
    w.scroll(20000, false);
    for (let i = 0; i < SETTLE_FRAMES + SLOW_RUN + 5; i++) env.frame();
    expect(env.log.filter((x) => x.startsWith('ratio'))).toEqual([]);
  });
});

describe('a press holds a bend in the fade', () => {
  it('no settle runs while a pen is down on the world; once it lifts, the bend settles back to flat', async () => {
    const w = await open();
    w.take(H / 2);
    w.scroll(10, true);
    env.frame();
    const ev = { isPrimary: true, pointerId: 2, pointerType: 'pen', clientX: W / 2, clientY: H / 2, timeStamp: env.now, target: els.canvas };
    env.emit('canvas:pointerdown', ev);
    expect(env.untilStopped(2000)).toBe(Infinity);
    expect(flats).toEqual([]);
    env.emit('window:pointerup', { ...ev, timeStamp: env.now });
    expect(env.untilStopped()).toBeLessThan(5000);
    expect(flats.length).toBe(1);
  });
});

describe('the column measured again (a resize, the sidebar collapsed)', () => {
  it('the first frame starts the camera over the column where it is now, not where it was read', async () => {
    let left = 340;
    const w = await open({ columnLeft: () => left });
    w.take(H / 2);
    w.scroll(100, false);
    env.frame();
    // Read at 340 in a 1280 layer: a 600 column centred, so the camera starts over x 0.
    expect(env.camera!.position.x).toBeCloseTo(0);
    w.dispose();
    world = null;
    flats.length = 0;
    env = new Env();
    left = 140;
    const moved = await open({ columnLeft: () => left });
    moved.take(H / 2);
    moved.scroll(100, false);
    env.frame();
    // Now at 140: the layer's middle (640) is 640 - (140 + 300) = 200 right of the column's.
    expect(env.camera!.position.x).toBeCloseTo(200);
  });
});
