// @vitest-environment node
/**
 * A post open over the world holds the world still (engine.ts `hold`, docs/world.md "Owner amendment, 2026-12-06: posts
 * open over the world"): no wheel, touch, key or pointer reaches it, its loop stops once settled, and when the post
 * closes (`unhold`) the camera and the path are exactly where they were. The real engine runs here on a stand-in
 * renderer and a stand-in DOM, with the frame clock and the idle queue driven by hand; what it hands the renderer each
 * frame (the camera, the scene's every position) is what is compared.
 */
import * as THREE from 'three';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorldBlock, WorldPage } from '../page';

const W = 1280;
const H = 800;

let now = 0;
let ticking = false;
let rafs = new Map<number, (t: number) => void>();
let rafId = 0;
let rafCount = 0;
let idles: (() => void)[] = [];
let idleId = 0;
const idleFns = new Map<number, () => void>();

/** A 2D context that draws nothing and measures every string at 8px a character. */
function fakeContext(): CanvasRenderingContext2D {
  const fns: Record<string, unknown> = {
    measureText: (s: string) => ({ width: s.length * 8, actualBoundingBoxAscent: 8, actualBoundingBoxDescent: 2 }),
    getImageData: () => ({ data: new Uint8ClampedArray(4) }),
    createLinearGradient: () => ({ addColorStop() {} }),
    createRadialGradient: () => ({ addColorStop() {} }),
    getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
  };
  const props: Record<string | symbol, unknown> = {};
  return new Proxy(props, {
    get: (target, key) => (key in fns ? fns[key as string] : key in target ? target[key] : () => undefined),
    set: (target, key, value) => {
      target[key] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
}

function fakeCanvas() {
  const listeners = new EventTarget();
  return Object.assign(listeners, {
    width: W,
    height: H,
    clientWidth: W,
    clientHeight: H,
    style: { setProperty() {}, removeProperty() {} },
    getContext: () => fakeContext(),
    getBoundingClientRect: () => ({ left: 0, top: 0, right: W, bottom: H, width: W, height: H }),
  });
}

/** What the renderer was last asked to draw: the camera's matrices and every object's place in the scene. */
let drawn: number[] = [];
const fakeRenderer = () => ({
  getPixelRatio: () => 1,
  setPixelRatio() {},
  getSize: (v: THREE.Vector2) => v.set(W, H),
  setSize() {},
  getDrawingBufferSize: (v: THREE.Vector2) => v.set(W, H),
  capabilities: { getMaxAnisotropy: () => 1 },
  initTexture() {},
  compileAsync: () => Promise.resolve(),
  // No GPU timer and no fences: the GPU watch measures nothing, so the pixel ratio never steps.
  getContext: () => ({ isContextLost: () => false, getExtension: () => null }),
  dispose() {},
  render(scene: THREE.Scene, camera: THREE.PerspectiveCamera) {
    scene.updateMatrixWorld(true);
    camera.updateMatrixWorld(true);
    const out = [...camera.matrixWorld.elements, ...camera.projectionMatrix.elements];
    scene.traverse((o) => {
      if (!o.visible) return;
      out.push(...o.matrixWorld.elements);
      const pos = (o as THREE.Mesh).geometry?.getAttribute?.('position');
      if (pos) for (let i = 0; i < pos.array.length; i += 97) out.push(pos.array[i]!);
    });
    drawn = out;
  },
});

const look = () => {
  const c = (hex: number) => new THREE.Color(hex);
  return {
    theme: {
      paper: c(0xfafafa),
      ink: c(0x0b0d10),
      muted: c(0x606873),
      sheet: c(0xf0f0f0),
      face: c(0xffffff),
      floor: c(0xe0e0e0),
      font: 'sans-serif',
      reading: 'sans-serif',
      mono: 'monospace',
      dir: 'ltr' as CanvasDirection,
      key: 'day',
    },
    width: W,
    height: H,
    left: 0,
  };
};

function page(): WorldPage {
  const blocks: WorldBlock[] = [];
  for (let i = 0; i < 40; i++) {
    blocks.push({
      id: i,
      kind: 'text',
      x: 0,
      y: 120 + i * 170,
      w: 640,
      h: 150,
      title: `Author ${i}`,
      meta: '@author · 1h',
      body: 'A post with a few words in it, enough for two lines on its face.',
      words: 14,
      href: `/u/author${i}/post/p${i}`,
      key: `p${i}`,
    });
  }
  return { width: 640, left: 320, length: 120 + 40 * 170, title: 'Home', sections: [], blocks };
}

/** Run one frame `ms` after the last. */
function frame(ms = 1000 / 60) {
  now += ms;
  const cbs = [...rafs.values()];
  rafs = new Map();
  for (const cb of cbs) cb(now);
  return rafs.size;
}
function frames(n: number, ms?: number) {
  for (let i = 0; i < n; i++) frame(ms);
}
/** Frames until the loop stops (at most `max`); how many it took, or -1. */
function untilStill(max = 600) {
  for (let i = 1; i <= max; i++) if (frame() === 0) return i;
  return -1;
}
/** The idle queue run dry, the clock moving half a millisecond a reading meanwhile, so building goes in slices. */
async function flushIdle() {
  ticking = true;
  for (let k = 0; k < 2000 && idles.length; k++) {
    const q = idles;
    idles = [];
    for (const fn of q) fn();
    await Promise.resolve();
  }
  for (let i = 0; i < 5; i++) await Promise.resolve();
  ticking = false;
}

let win: EventTarget & Record<string, unknown>;
let doc: EventTarget & Record<string, unknown>;

beforeEach(() => {
  now = 1000;
  rafs = new Map();
  rafCount = 0;
  idles = [];
  drawn = [];
  win = Object.assign(new EventTarget(), {
    innerWidth: W + 200,
    innerHeight: H,
    devicePixelRatio: 1,
    setTimeout: (fn: () => void) => (idles.push(fn), 1),
    clearTimeout() {},
  }) as unknown as EventTarget & Record<string, unknown>;
  doc = Object.assign(new EventTarget(), {
    hidden: false,
    documentElement: { dir: 'ltr' },
    createElement: () => fakeCanvas(),
  }) as unknown as EventTarget & Record<string, unknown>;
  vi.stubGlobal('window', win);
  vi.stubGlobal('document', doc);
  vi.stubGlobal('matchMedia', () => ({ matches: false }));
  vi.stubGlobal('requestIdleCallback', (fn: () => void) => {
    const id = ++idleId;
    const run = () => idleFns.delete(id) && fn();
    idleFns.set(id, fn);
    idles.push(run);
    return id;
  });
  vi.stubGlobal('cancelIdleCallback', (id: number) => idleFns.delete(id));
  vi.stubGlobal('requestAnimationFrame', (cb: (t: number) => void) => {
    rafCount++;
    rafs.set(++rafId, cb);
    return rafId;
  });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => rafs.delete(id));
  vi.stubGlobal(
    'MutationObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.spyOn(performance, 'now').mockImplementation(() => (ticking ? (now += 0.5) : now));
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

async function openWorld(dropFirst?: (b: WorldBlock) => boolean) {
  const { createWorld } = await import('../engine');
  const canvas = fakeCanvas();
  const links: string[] = [];
  const kinds: string[] = [];
  const world = createWorld({
    canvas: canvas as unknown as HTMLCanvasElement,
    ink: fakeCanvas() as unknown as HTMLCanvasElement,
    host: Object.assign(fakeCanvas(), { contains: () => true }) as unknown as HTMLElement,
    page: page(),
    look: look(),
    renderer: fakeRenderer() as unknown as THREE.WebGLRenderer,
    seed: 7,
    onState: () => {},
    onLink: (href, _title, pointerType) => {
      links.push(href);
      kinds.push(pointerType);
    },
  });
  // Named before any block is built (they are built between frames, a few at a time).
  if (dropFirst) world.drop(dropFirst);
  await flushIdle();
  await world.ready;
  expect(world.open(400, false)).toBe(true);
  // The opening on the clock, then a scroll along the page, and the world comes to rest.
  frames(60);
  world.scroll(900, true);
  expect(untilStill()).toBeGreaterThan(0);
  return { world, canvas, links, kinds };
}

const wheel = (deltaY: number) => Object.assign(new Event('wheel', { cancelable: true }), { deltaY, deltaMode: 0 });
const key = (k: string) =>
  Object.assign(new Event('keydown', { cancelable: true }), { key: k, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false });

describe('a post open over the world', () => {
  it('reaches no input, stops its loop, and is found exactly where it was when the post closes', async () => {
    const { world, canvas } = await openWorld();
    const before = drawn.slice();
    expect(before.length).toBeGreaterThan(1000);

    world.hold();
    expect(untilStill()).toBeGreaterThan(0);
    const rafsHeld = rafCount;
    // Every way the reader moves the world, while the post is open: none of it reaches the world.
    canvas.dispatchEvent(wheel(400));
    (doc as unknown as { body: unknown }).body = {};
    const keyDown = key('PageDown');
    Object.defineProperty(keyDown, 'target', { value: doc.body });
    win.dispatchEvent(keyDown);
    world.scroll(600, true);
    world.grab();
    world.drag(-300, now);
    world.release(now + 16);
    frames(30);
    expect(rafs.size).toBe(0);
    expect(rafCount - rafsHeld).toBeLessThanOrEqual(1);
    expect(drawn).toEqual(before);

    world.unhold();
    expect(untilStill()).toBeGreaterThan(0);
    // The camera, the path and every tile are where they were before the post opened.
    expect(drawn).toEqual(before);

    // And input reaches it again.
    world.scroll(300, true);
    frames(20);
    expect(drawn).not.toEqual(before);
    world.dispose();
  });

  it('stops a glide under way where the camera is, and goes on from there afterwards', async () => {
    const { world } = await openWorld();
    // A wheel notch's glide, a few frames in, when the post opens.
    world.scroll(600, false);
    frames(4);
    world.hold();
    frame();
    const held = drawn.slice();
    expect(untilStill()).toBeGreaterThan(0);
    // Nothing moved after the frame that held it: no glide under the post.
    expect(drawn).toEqual(held);
    world.unhold();
    expect(untilStill()).toBeGreaterThan(0);
    expect(drawn).toEqual(held);
    // The next scroll goes on from where it stopped: a short one moves it a short way, never on to the old glide's end.
    world.scroll(1, true);
    expect(untilStill()).toBeGreaterThan(0);
    const cam = (d: number[]) => d.slice(12, 15);
    const moved = Math.hypot(...cam(drawn).map((v, i) => v - cam(held)[i]!));
    expect(moved).toBeLessThan(20);
    world.dispose();
  });

  it('drops the tiles a removal names, built and still to be built, and keeps the rest', async () => {
    const { world, canvas, links } = await openWorld();
    // A click lifts a tile and names its post; the post is deleted from the panel: the tile leaves the world.
    const pointer = (type: string, x: number, y: number) =>
      Object.assign(new Event(type), { isPrimary: true, pointerId: 1, pointerType: 'mouse', clientX: x, clientY: y, button: 0 });
    for (const y of [0.6, 0.5, 0.7, 0.4]) {
      if (links.length) break;
      canvas.dispatchEvent(pointer('pointerdown', W / 2, y * H));
      const up = pointer('pointerup', W / 2, y * H);
      Object.defineProperty(up, 'target', { value: canvas });
      win.dispatchEvent(up);
    }
    expect(links).toHaveLength(1);
    world.hold();
    expect(untilStill()).toBeGreaterThan(0);
    const before = drawn.slice();
    world.unhold();
    world.drop((b) => b.href === links[0]);
    expect(untilStill()).toBeGreaterThan(0);
    // Fewer objects drawn: the tile, its letters and its shadow are gone.
    expect(drawn.length).toBeLessThan(before.length);
    world.dispose();
  });

  it('never builds a tile a removal named before it was built', async () => {
    const full = await openWorld();
    const all = drawn.length;
    full.world.dispose();
    const named = await openWorld((b) => b.href === '/u/author7/post/p7' || b.href === '/u/author8/post/p8');
    expect(drawn.length).toBeLessThan(all);
    named.world.dispose();
  });

  it("tells the link's opener which pointer tapped it (a touch's or a pen's trailing click is swallowed by it)", async () => {
    const { world, canvas, links, kinds } = await openWorld();
    const tap = (pointerType: string, y: number) => {
      const pointer = (type: string) =>
        Object.assign(new Event(type), { isPrimary: true, pointerId: 1, pointerType, clientX: W / 2, clientY: y * H, button: 0 });
      canvas.dispatchEvent(pointer('pointerdown'));
      const up = pointer('pointerup');
      Object.defineProperty(up, 'target', { value: canvas });
      win.dispatchEvent(up);
    };
    const y = [0.6, 0.5, 0.7, 0.4].find((at) => (tap('mouse', at), links.length > 0));
    expect(y).toBeDefined();
    for (const kind of ['touch', 'pen']) {
      // The post closes and the tile settles back before the next tap.
      world.hold();
      expect(untilStill()).toBeGreaterThan(0);
      world.unhold();
      expect(untilStill()).toBeGreaterThan(0);
      tap(kind, y!);
    }
    expect(kinds).toEqual(['mouse', 'touch', 'pen']);
    expect(new Set(links).size).toBe(1);
    world.dispose();
  });

  it('lifts the tapped tile while the post is open and settles it back exactly when it closes', async () => {
    const { world, canvas, links } = await openWorld();
    const before = drawn.slice();
    const pointer = (type: string, x: number, y: number) =>
      Object.assign(new Event(type), { isPrimary: true, pointerId: 1, pointerType: 'mouse', clientX: x, clientY: y, button: 0 });
    // A click on a tile near the middle of the window, where the posts are read.
    for (const y of [0.6, 0.5, 0.7, 0.4]) {
      if (links.length) break;
      canvas.dispatchEvent(pointer('pointerdown', W / 2, y * H));
      const up = pointer('pointerup', W / 2, y * H);
      Object.defineProperty(up, 'target', { value: canvas });
      win.dispatchEvent(up);
    }
    expect(links).toHaveLength(1);
    expect(links[0]).toMatch(/^\/u\/author\d+\/post\/p\d+$/);
    // The post opens over the world: the tile lifts, then the loop stops with it up.
    world.hold();
    expect(untilStill()).toBeGreaterThan(0);
    const up = drawn.slice();
    expect(up).not.toEqual(before);
    canvas.dispatchEvent(wheel(800));
    frames(10);
    expect(drawn).toEqual(up);
    // Closed: the tile settles back, and the world is as it was before the click.
    world.unhold();
    frames(3);
    expect(drawn).not.toEqual(up);
    expect(untilStill()).toBeGreaterThan(0);
    expect(drawn).toEqual(before);
    world.dispose();
  });
});
