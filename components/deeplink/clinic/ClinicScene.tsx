/**
 * The clinic walk's frame loop and its lazy three.js stage. The document scroll is the walk; the words of each room are
 * fixed layers (`[data-layer]`, written in `ClinicPage.tsx`) that this file scales, fades and blurs as the walk passes them.
 * The React tree owns every node here: the loop only writes styles, `data-on` and `data-live` on the layers, tells the page
 * when the room or the metres change (a few dozen times for the whole walk) and hands the stage the walk, the pointer and
 * the time (`stage/frame.ts`), so nothing is rendered by React per frame.
 *
 * The picture is `stage/ClinicStage.tsx`, loaded with `lazy()` after the page has armed itself, so three.js and
 * react-three-fiber are in no other route's bundle and the words work before, and without, it. Its canvas is
 * `frameloop="demand"`: it draws when this loop calls `invalidate`, nothing else wakes it.
 *
 * Cost: while the walk is moving, one scene render a frame (the stage's header says what that holds); its pixel ratio and
 * quality tier follow the frame times (`stage/quality.ts`). Once the walk and the look have settled the loop draws only at the
 * stage's idle rate (the products turning: 30 frames a second on the top tier, 20 on the middle one) and on the lowest tier it
 * stops altogether until the next scroll or pointer move. The loop reads no layout (the room height, the text direction and the
 * screen width are measured on resize), allocates nothing per frame and sets React state only when the room or the metres
 * change. The text layers move by transform, opacity and a blur that is on only while a layer is crossing; for about
 * half of each room the words are held sharp.
 *
 * One `requestAnimationFrame` loop, started and stopped by `sync()`: it runs only while the host is on screen, the tab is
 * visible and the Globe motion setting is not Still (`motionStill()`). Under Still there is no loop: one frame is drawn
 * whenever the scroll settles, and the words switch without scale or blur. Without WebGL, or on a weak device
 * (`lib/low-end.ts`), the stage is never loaded, the host stays a plain gradient and the words work the same way as under
 * Still.
 */
import { Component, Suspense, lazy, useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { motionStill } from '@/lib/appearance/prefs';
import { clamp, lerp } from '@/lib/core/math';
import { isLowEndCapability } from '@/lib/low-end';
import type { StageFrame } from './stage/frame';
import { metresAt } from './stage/route';

// The only import of the stage: a separate chunk, fetched once the page is armed and a WebGL context is possible.
const ClinicStage = lazy(() => import('./stage/ClinicStage'));

export interface ClinicProgress {
  /** The room the walk is nearest to. */
  at: number;
  /** Whole metres walked from the lobby, counted along the route (it turns corners). */
  metres: number;
  /** True until the first sliver of the walk, while the hint is shown. */
  start: boolean;
}

/** `pending` before the stage has drawn (server HTML, chunk loading), then `gl` for a picture or `flat` for the gradient ground. */
export type ClinicMode = 'pending' | 'gl' | 'flat';

const SETTLE_MS = 90;
const WIDE_PX = 760;

const smooth = (a: number, b: number, x: number) => {
  const k = clamp((x - a) / (b - a), 0, 1);
  return k * k * (3 - 2 * k);
};
const side = (i: number) => (i % 2 === 0 ? 1 : -1);

function stillWanted(): boolean {
  return motionStill();
}

/** True when a WebGL context can be made here. The probe is released at once so it does not count against the page's limit. */
function webglPossible(): boolean {
  try {
    const probe = document.createElement('canvas');
    const gl = (probe.getContext('webgl2') || probe.getContext('webgl')) as WebGLRenderingContext | null;
    if (!gl) return false;
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    return true;
  } catch {
    return false;
  }
}

/** A chunk that fails to load, or a scene that throws, leaves the gradient ground and the words; it never takes the page down. */
class StageBoundary extends Component<{ onError: () => void; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch() {
    this.props.onError();
  }
  render() {
    return this.state.failed ? null : this.props.children;
  }
}

export function ClinicScene({
  rootRef,
  onProgress,
  onMode,
}: {
  rootRef: React.RefObject<HTMLElement | null>;
  onProgress: (p: ClinicProgress) => void;
  onMode: (m: ClinicMode) => void;
}) {
  const hostRef = useRef<HTMLDivElement>(null);
  const [mount, setMount] = useState(false);
  const [live, setLive] = useState(false);
  // The latest callbacks, so the effect below runs once and the loop never restarts for a re-render.
  const callbacks = useRef({ onProgress, onMode });
  callbacks.current = { onProgress, onMode };
  const frameRef = useRef<StageFrame>({ walk: 0, lookX: 0, lookY: 0, shift: 0, up: 0, seconds: 0, rooms: 0, moving: true, idleFps: 30 });
  const invalidateRef = useRef<(() => void) | null>(null);
  const control = useRef({ ready: () => {}, lost: () => {} });

  useEffect(() => {
    const root = rootRef.current;
    const host = hostRef.current;
    if (!root || !host) return;
    const layers = Array.from(root.querySelectorAll<HTMLElement>('[data-layer]'));
    const rooms = layers.length;
    if (rooms === 0) return;
    frameRef.current.rooms = rooms;

    let flat = isLowEndCapability() || !webglPossible();
    let still = stillWanted();
    let rtl = false;
    let roomPx = window.innerHeight;
    let wide = window.innerWidth > WIDE_PX;
    let wasMoving = true;
    let lastDraw = 0;
    let target = 0;
    let walk = 0;
    let lookX = 0;
    let lookY = 0;
    let smoothX = 0;
    let smoothY = 0;
    let frame = 0;
    let started = 0;
    let inView = true;
    let disposed = false;
    let settleTimer = 0;
    let liveNow = false;
    let last: ClinicProgress = { at: -1, metres: -1, start: true };
    const lastLayer: string[] = layers.map(() => '');

    if (flat) callbacks.current.onMode('flat');
    else setMount(true);

    const animated = () => !flat && !still;

    const measure = () => {
      rtl = getComputedStyle(host).direction === 'rtl';
      roomPx = Math.max(1, root.querySelector<HTMLElement>('[data-room]')?.offsetHeight ?? window.innerHeight);
      wide = window.innerWidth > WIDE_PX;
    };
    const read = () => {
      target = clamp(window.scrollY / roomPx, 0, rooms - 1);
    };

    /** How far either side of a room's stop, in rooms, its words stay sharp and unmoved. */
    const HOLD = 0.24;

    /** The words: up out of the distance, held, and passed behind you. Under Still, only the current room, flat. */
    const place = (p: number) => {
      const here = Math.round(p);
      for (let k = 0; k < rooms; k++) {
        const layer = layers[k]!;
        const d = p - k;
        let key: string;
        let opacity: number;
        if (animated()) {
          // Held sharp and still for HOLD of a room either side of its stop (close to half the scroll), then it leaves
          // quickly: the owner asked for more time with the text unblurred.
          const e = Math.sign(d) * Math.max(0, Math.abs(d) - HOLD);
          opacity = clamp(1 - Math.abs(e) * 5, 0, 1);
          const blur = e !== 0 ? `blur(${(Math.abs(e) * 18).toFixed(1)}px)` : 'none';
          key = `${opacity.toFixed(3)}|${e.toFixed(4)}|${blur}`;
          if (key !== lastLayer[k]) {
            lastLayer[k] = key;
            layer.style.opacity = opacity.toFixed(3);
            layer.style.visibility = opacity <= 0 ? 'hidden' : 'visible';
            layer.style.transform = `scale(${(1 + e * 1.2).toFixed(4)}) translate3d(0,${(-e * 9).toFixed(2)}vh,0)`;
            layer.style.filter = blur;
          }
          layer.toggleAttribute('data-on', Math.abs(d) < 0.3);
          layer.toggleAttribute('data-live', opacity > 0.7);
        } else {
          const current = k === here;
          opacity = current ? 1 : 0;
          key = String(opacity);
          if (key !== lastLayer[k]) {
            lastLayer[k] = key;
            layer.style.opacity = key;
            layer.style.visibility = current ? 'visible' : 'hidden';
            layer.style.transform = 'none';
            layer.style.filter = 'none';
          }
          layer.toggleAttribute('data-on', current);
          layer.toggleAttribute('data-live', current);
        }
      }
      const next: ClinicProgress = { at: here, metres: metresAt(p), start: p < 0.15 };
      if (next.at !== last.at || next.metres !== last.metres || next.start !== last.start) {
        last = next;
        callbacks.current.onProgress(next);
      }
    };

    /** Hands the stage this frame's walk, look and time, and asks it to draw. */
    const draw = (seconds: number) => {
      const i = Math.min(Math.floor(walk), rooms - 1);
      const f = walk - i;
      const j = Math.min(i + 1, rooms - 1);
      const to = frameRef.current;
      to.walk = walk;
      to.seconds = seconds;
      to.shift = lerp(side(i), side(j), smooth(0.18, 0.7, f)) * (wide ? 0.36 : 0);
      to.up = wide ? 0 : 0.3;
      to.lookX = rtl ? -smoothX : smoothX;
      to.lookY = smoothY;
      invalidateRef.current?.();
    };

    /** One frame at the settled position: what Still and the no-WebGL ground use. */
    const paintOnce = () => {
      if (disposed) return;
      read();
      walk = target;
      smoothX = 0;
      smoothY = 0;
      place(walk);
      draw(0);
    };

    const tick = (now: number) => {
      frame = 0;
      if (disposed || !animated() || !inView || document.hidden) return;
      const to = frameRef.current;
      const walkDone = Math.abs(target - walk) < 0.0005;
      walk = walkDone ? target : lerp(walk, target, 0.075);
      smoothX = Math.abs(lookX - smoothX) < 0.0005 ? lookX : lerp(smoothX, lookX, 0.05);
      smoothY = Math.abs(lookY - smoothY) < 0.0005 ? lookY : lerp(smoothY, lookY, 0.05);
      const moving = !walkDone || smoothX !== lookX || smoothY !== lookY;
      to.moving = moving;
      if (moving || wasMoving) {
        // The walk or the look is easing (or has just stopped): the words and the picture follow every frame.
        wasMoving = moving;
        place(walk);
        draw((now - started) / 1000);
        lastDraw = now;
        frame = requestAnimationFrame(tick);
        return;
      }
      // Settled: the products turn at the stage's idle rate (none for the lowest tier, which then stops this loop until the
      // next scroll or pointer move), and nothing else changes.
      const fps = to.idleFps;
      if (fps <= 0) return;
      if (now - lastDraw >= 1000 / fps - 3) {
        draw((now - started) / 1000);
        lastDraw = now;
      }
      frame = requestAnimationFrame(tick);
    };

    /** Starts or stops the one loop to match what can be seen and what the reader asked for. */
    const sync = () => {
      const run = !disposed && animated() && inView && !document.hidden;
      if (run && !frame) {
        if (!started) started = performance.now();
        frame = requestAnimationFrame(tick);
      } else if (!run && frame) {
        cancelAnimationFrame(frame);
        frame = 0;
      }
      if (run !== liveNow) {
        liveNow = run;
        setLive(run);
      }
    };

    const onScroll = () => {
      read();
      wasMoving = true;
      if (animated()) {
        sync();
        return;
      }
      window.clearTimeout(settleTimer);
      settleTimer = window.setTimeout(paintOnce, SETTLE_MS);
    };
    const onResize = () => {
      measure();
      read();
      if (!animated()) paintOnce();
    };
    const onPointer = (e: PointerEvent) => {
      if (e.pointerType === 'touch' || !animated()) return;
      lookX = (e.clientX / window.innerWidth) * 2 - 1;
      lookY = -((e.clientY / window.innerHeight) * 2 - 1);
      wasMoving = true;
      sync();
    };
    const onVisibility = () => {
      sync();
    };
    const onMotion = () => {
      still = stillWanted();
      sync();
      if (!animated()) {
        lookX = 0;
        lookY = 0;
        paintOnce();
      }
    };

    control.current = {
      // The stage can draw: show it, and give it its first frame.
      ready: () => {
        if (disposed) return;
        callbacks.current.onMode('gl');
        if (animated()) sync();
        paintOnce();
      },
      // The context was lost: drop the stage, keep the gradient and the words.
      lost: () => {
        if (disposed) return;
        flat = true;
        invalidateRef.current = null;
        setMount(false);
        sync();
        callbacks.current.onMode('flat');
        paintOnce();
      },
    };

    measure();
    read();
    walk = target;
    place(walk);
    sync();

    const io = new IntersectionObserver((entries) => {
      inView = entries[entries.length - 1]?.isIntersecting ?? true;
      sync();
    });
    io.observe(host);
    const motionWatch = new MutationObserver(onMotion);
    motionWatch.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onResize);
    window.addEventListener('pointermove', onPointer, { passive: true });
    document.addEventListener('visibilitychange', onVisibility);

    return () => {
      disposed = true;
      control.current = { ready: () => {}, lost: () => {} };
      invalidateRef.current = null;
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      window.clearTimeout(settleTimer);
      io.disconnect();
      motionWatch.disconnect();
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onResize);
      window.removeEventListener('pointermove', onPointer);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [rootRef]);

  return (
    <div ref={hostRef} className="dlc-gl" aria-hidden="true">
      {mount ? (
        <StageBoundary onError={() => control.current.lost()}>
          <Suspense fallback={null}>
            <ClinicStage
              frame={frameRef}
              live={live}
              onReady={(invalidate) => {
                invalidateRef.current = invalidate;
                control.current.ready();
              }}
              onLost={() => control.current.lost()}
            />
          </Suspense>
        </StageBoundary>
      ) : null}
    </div>
  );
}
