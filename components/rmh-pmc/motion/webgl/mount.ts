/**
 * The one foundation under every RMH PMC WebGL effect. Nothing here imports
 * three.js: an effect's module does, and this file only reaches it through the
 * `load()` the caller hands in (a dynamic `import()`), so none of three ends up
 * in a route's entry chunk.
 *
 * `mountWebglEffect` owns everything an effect should not repeat:
 *  - client only; skipped under reduced motion or when WebGL cannot be created
 *  - the effect module is loaded lazily, and the canvas is added to the page
 *    only once the effect exists (so a failure never leaves a blank box)
 *  - the frame loop runs only while the host is near the viewport and the tab
 *    is visible
 *  - the pixel ratio is capped at 1.5 (1 on phones)
 *  - the canvas and the host are watched for size; a lost context tears the
 *    effect down and reports a fallback
 *  - `destroy()` disposes the effect, the renderer, forces the context loss and
 *    removes every listener it added
 *
 * An effect implements `WebglEffect` and keeps its frame loop free of
 * allocations (preallocated vectors, uniforms written in place).
 */

import { registerCanvasRedraw } from '@/lib/render/canvas-redraw';
import { motionStill } from '@/lib/appearance/prefs';

/** What an effect hands back to the mount. */
export interface WebglEffect {
  /** CSS pixel size of the host and the pixel ratio to render at. Called once, then on every host resize. */
  resize(width: number, height: number, pixelRatio: number): void;
  /** One frame. `time` and `dt` are seconds; `dt` is clamped to 50ms. */
  frame(time: number, dt: number): void;
  /** Release geometries, materials, textures, render targets and listeners the effect added. */
  dispose(): void;
  /** The renderer, so the mount can always dispose it and force the context loss. */
  renderer: { dispose(): void; forceContextLoss(): void };
}

export interface EffectContext<P> {
  canvas: HTMLCanvasElement;
  host: HTMLElement;
  params: P;
  /** True for narrow screens: effects use fewer particles and smaller targets. */
  phone: boolean;
}

export interface EffectModule<P> {
  create(ctx: EffectContext<P>): WebglEffect | Promise<WebglEffect>;
}

export type SkipReason = 'server' | 'reduced-motion' | 'no-webgl';
export type FallbackReason = SkipReason | 'load-failed' | 'context-lost';

export interface Environment {
  matchMedia?: (query: string) => { matches: boolean };
  /** The site's Still motion setting (lib/appearance/prefs.ts). */
  still?: () => boolean;
  createCanvas?: () => { getContext(kind: string): unknown };
}

export const PHONE_QUERY = '(max-width: 768px)';
export const MAX_PIXEL_RATIO = 1.5;

/** The pixel ratio to render at: the device's, capped at 1.5, and 1 on phones. */
export function pixelRatioFor(devicePixelRatio: number, phone: boolean): number {
  if (phone) return 1;
  const dpr = Number.isFinite(devicePixelRatio) && devicePixelRatio > 0 ? devicePixelRatio : 1;
  return Math.min(dpr, MAX_PIXEL_RATIO);
}

export function isPhone(env: Environment = defaultEnv()): boolean {
  return env.matchMedia?.(PHONE_QUERY).matches ?? false;
}

function defaultEnv(): Environment {
  if (typeof window === 'undefined') return {};
  return {
    matchMedia: typeof window.matchMedia === 'function' ? (q) => window.matchMedia(q) : undefined,
    still: motionStill,
    createCanvas: () => document.createElement('canvas'),
  };
}

let probed: boolean | null = null;

/** Can a WebGL context be created here? The probe context is released at once and the answer is cached. */
export function webglAvailable(env?: Environment): boolean {
  const useCache = env === undefined;
  if (useCache && probed !== null) return probed;
  const e = env ?? defaultEnv();
  let ok: boolean;
  try {
    const canvas = e.createCanvas?.();
    const gl = (canvas?.getContext('webgl2') ?? canvas?.getContext('webgl')) as
      | { getExtension(name: string): { loseContext(): void } | null }
      | null
      | undefined;
    ok = Boolean(gl);
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
  } catch {
    // A blocked or crashed GPU throws from getContext on some browsers: that is "no WebGL".
    ok = false;
  }
  if (useCache) probed = ok;
  return ok;
}

/** Why an effect should not start here, or null when it may. */
export function webglSkipReason(env?: Environment): SkipReason | null {
  if (!env && typeof window === 'undefined') return 'server';
  const e = env ?? defaultEnv();
  if (e.still?.()) return 'reduced-motion';
  if (!webglAvailable(env)) return 'no-webgl';
  return null;
}

export interface MountOptions<P> {
  /** Sized and watched for visibility. */
  host: HTMLElement;
  /** Where the canvas goes (defaults to the host). */
  container?: HTMLElement;
  /**
   * What decides "near the viewport" (defaults to the host). Use it when the host is hidden until the effect is
   * ready, so its own box cannot say whether the section is near.
   */
  watch?: HTMLElement;
  /** `() => import('./webgl/thing')`: the only door to three.js. */
  load: () => Promise<EffectModule<P>>;
  params: P;
  /** IntersectionObserver margin: how close counts as near. */
  rootMargin?: string;
  className?: string;
  onReady?: () => void;
  onFallback?: (reason: FallbackReason) => void;
}

export interface MountHandle {
  destroy(): void;
}

export function mountWebglEffect<P>(options: MountOptions<P>): MountHandle {
  const { host, load, params, rootMargin = '200px 0px', onReady, onFallback } = options;
  const container = options.container ?? host;
  const watch = options.watch ?? host;
  const skip = webglSkipReason();
  if (skip) {
    onFallback?.(skip);
    return { destroy() {} };
  }

  const phone = isPhone();
  const canvas = document.createElement('canvas');
  canvas.className = `fx-canvas ${options.className ?? ''}`.trim();
  canvas.setAttribute('aria-hidden', 'true');

  let effect: WebglEffect | null = null;
  let destroyed = false;
  let intersecting = typeof IntersectionObserver === 'undefined';
  let began = false;
  let raf = 0;
  let last = 0;
  let framesDrawn = 0;
  let io: IntersectionObserver | null = null;
  let ro: ResizeObserver | null = null;
  let releaseRedraw: (() => void) | null = null;

  const tick = (now: number) => {
    raf = requestAnimationFrame(tick);
    const dt = Math.min((now - last) / 1000, 0.05);
    last = now;
    effect?.frame(now / 1000, dt);
    if (framesDrawn < 2 && ++framesDrawn === 2) canvas.dataset.live = 'true';
  };
  const start = () => {
    if (raf || !effect) return;
    last = performance.now();
    raf = requestAnimationFrame(tick);
  };
  const stop = () => {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
  };
  const sync = () => {
    if (effect && intersecting && !document.hidden) start();
    else stop();
  };
  const resize = () => {
    const w = host.clientWidth;
    const h = host.clientHeight;
    if (!effect || w < 1 || h < 1) return;
    effect.resize(w, h, pixelRatioFor(window.devicePixelRatio, phone));
  };

  const teardown = () => {
    if (destroyed) return;
    destroyed = true;
    stop();
    document.removeEventListener('visibilitychange', sync);
    canvas.removeEventListener('webglcontextlost', onLost);
    io?.disconnect();
    ro?.disconnect();
    releaseRedraw?.();
    releaseRedraw = null;
    const e = effect;
    effect = null;
    if (e) {
      try {
        e.dispose();
      } finally {
        e.renderer.dispose();
        e.renderer.forceContextLoss();
      }
    }
    canvas.remove();
  };
  function onLost(event: Event) {
    event.preventDefault();
    teardown();
    onFallback?.('context-lost');
  }

  const begin = async () => {
    try {
      const mod = await load();
      if (destroyed) return;
      const made = await mod.create({ canvas, host, params, phone });
      if (destroyed) {
        made.dispose();
        made.renderer.dispose();
        made.renderer.forceContextLoss();
        return;
      }
      effect = made;
      // WebGL keeps no picture between frames, so a reader (the idle takeover's capture) asks for one.
      releaseRedraw = registerCanvasRedraw(canvas, () => {
        effect?.frame(performance.now() / 1000, 0);
      });
    } catch (error) {
      if (!destroyed) {
        destroyed = true;
        io?.disconnect();
        canvas.remove();
        onFallback?.('load-failed');
      }
      // An unavailable effect is a fallback, not a crash; anything else should reach the console.
      if (!(error instanceof Error && error.name === 'FallbackError')) console.error(error);
      return;
    }
    container.appendChild(canvas);
    canvas.addEventListener('webglcontextlost', onLost);
    if (typeof ResizeObserver !== 'undefined') {
      ro = new ResizeObserver(resize);
      ro.observe(host);
    }
    resize();
    sync();
    onReady?.();
  };

  // Nothing is loaded until the section is near the viewport (and then only once).
  document.addEventListener('visibilitychange', sync);
  if (typeof IntersectionObserver === 'undefined') {
    void begin();
  } else {
    io = new IntersectionObserver(
      (entries) => {
        const entry = entries[entries.length - 1];
        if (entry) intersecting = entry.isIntersecting;
        if (intersecting && !began) {
          began = true;
          void begin();
        }
        sync();
      },
      { rootMargin },
    );
    io.observe(watch);
  }

  return { destroy: teardown };
}

/** Throw from an effect's `create` when it cannot run (for example, a picture 404s): the mount reports a fallback quietly. */
export class FallbackError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'FallbackError';
  }
}
