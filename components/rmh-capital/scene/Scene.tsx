/**
 * A 3D scene's host: the still, always, and the lazy react-three-fiber stage over it when the device and the tape
 * allow. Nothing here imports three, so a page may render it from its entry chunk.
 *
 * ```tsx
 * const loadArc = () => import('./arc/ArcScene');   // module level: the same function on every render
 * <Scene name="arc" className="rc-scene--wide" still={<ArcStill />} load={loadArc} sceneProps={{ stackId: 'firm' }} />
 * ```
 *
 * - The still is what the server sends, and what phones, reduced motion, "Motion: Still", no-WebGL and low-end
 *   devices keep. It stays in the DOM (and in the accessibility tree, if it carries text) after the scene goes live;
 *   it only fades out under the canvas. The canvas is `aria-hidden`.
 * - The stage (`Stage.tsx`, which pulls in three and fiber) is fetched only once the host is within one screen of the
 *   tape's viewport, and unmounted (its context released) when the host is more than two screens away.
 * - A lost context, or a scene that fails to load, puts the still back for the rest of the visit.
 */
import { Component, Suspense, lazy, useCallback, useEffect, useRef, useState } from 'react';
import type { ComponentType, ReactNode } from 'react';
import { nextMounted, proximityOf, readSceneEnv } from './decide';
import type { Proximity } from './decide';
import type { SceneProps as BaseSceneProps } from './context';
import type { StageProps } from './Stage';

// `lazy` drops the stage's type parameter; restore it (a type-only import: nothing of three reaches this chunk).
const Stage = lazy(() => import('./Stage')) as unknown as <P>(props: StageProps<P>) => ReactNode;

/** What a scene file default-exports: a component rendered inside the stage's `<Canvas>`. */
export type SceneModule<P> = { default: ComponentType<P & BaseSceneProps> };

export interface SceneHostProps<P extends object = Record<string, unknown>> {
  /** A short id: `arc`, `hex`, `coins`, `globe`, `tombstone`. Printed as `data-rc-scene`. */
  name: string;
  /** Sizing helpers from styles/scene.css (`rc-scene--square`, `rc-scene--wide`, ...) or the page's own. */
  className?: string;
  /** The SVG or DOM picture of the same scene, shown before load and wherever the scene does not run. */
  still: ReactNode;
  /** `() => import('./arc/ArcScene')`, defined at module level (it keys the lazy component). */
  load: () => Promise<SceneModule<P>>;
  /** Handed to the scene component. Changing them re-renders the scene; it does not remount the canvas. */
  sceneProps?: P;
  /**
   * When the scene stands for something (the firm's mark), its accessible name: the host becomes `role="img"`.
   * Leave it out when the still is decorative or carries its own text.
   */
  label?: string;
}

/** Fails closed: a scene that throws while loading or rendering leaves the still. */
class StageBoundary extends Component<{ onError: () => void; children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  override componentDidCatch(error: unknown) {
    this.props.onError();
    console.error(error);
  }
  override render() {
    return this.state.failed ? null : this.props.children;
  }
}

export function Scene<P extends object = Record<string, unknown>>({
  name,
  className = '',
  still,
  load,
  sceneProps,
  label,
}: SceneHostProps<P>) {
  const hostRef = useRef<HTMLDivElement>(null);
  const [mounted, setMounted] = useState(false);
  const [live, setLive] = useState(false);
  const failedRef = useRef(false);
  // Read by the stage every tick: on screen now (no margin).
  const visibleRef = useRef(false);

  const proximity = useRef<Proximity>('far');
  const decide = useCallback(() => {
    setMounted((m) => {
      const next = nextMounted(m, readSceneEnv(failedRef.current), proximity.current);
      if (!next) setLive(false);
      return next;
    });
  }, []);

  useEffect(() => {
    const host = hostRef.current;
    if (!host || typeof IntersectionObserver === 'undefined') return;
    const root = host.closest<HTMLElement>('[data-rc-scroller]');
    let withinOne = false;
    let withinTwo = false;
    const update = () => {
      proximity.current = proximityOf(withinOne, withinTwo);
      decide();
    };
    // Percent margins are of the root: one screen, and two, on every side (stacks scroll vertically on phones).
    const one = new IntersectionObserver(
      (es) => {
        withinOne = es[es.length - 1]?.isIntersecting ?? false;
        update();
      },
      { root, rootMargin: '100% 100% 100% 100%' },
    );
    const two = new IntersectionObserver(
      (es) => {
        withinTwo = es[es.length - 1]?.isIntersecting ?? false;
        update();
      },
      { root, rootMargin: '200% 200% 200% 200%' },
    );
    const seen = new IntersectionObserver(
      (es) => {
        visibleRef.current = es[es.length - 1]?.isIntersecting ?? false;
      },
      { root },
    );
    one.observe(host);
    two.observe(host);
    seen.observe(host);

    // Either motion setting can change while the page is open; so can the pointer and the width.
    const queries = ['(prefers-reduced-motion: reduce)', '(pointer: fine)'].map((q) => window.matchMedia(q));
    for (const q of queries) q.addEventListener('change', decide);
    window.addEventListener('resize', decide, { passive: true });
    const mo = new MutationObserver(decide);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });

    return () => {
      one.disconnect();
      two.disconnect();
      seen.disconnect();
      for (const q of queries) q.removeEventListener('change', decide);
      window.removeEventListener('resize', decide);
      mo.disconnect();
    };
  }, [decide]);

  const onReady = useCallback(() => setLive(true), []);
  const onFail = useCallback(() => {
    failedRef.current = true;
    setLive(false);
    setMounted(false);
  }, []);

  return (
    <div
      ref={hostRef}
      className={`rc-scene ${className}`.trim()}
      data-rc-scene={name}
      data-live={live ? '' : undefined}
      role={label ? 'img' : undefined}
      aria-label={label}
    >
      <div className="rc-scene-still">{still}</div>
      {mounted ? (
        <StageBoundary onError={onFail}>
          <Suspense fallback={null}>
            <Stage
              host={hostRef}
              visible={visibleRef}
              load={load}
              sceneProps={{ ...sceneProps, sceneName: name } as P & BaseSceneProps}
              onReady={onReady}
              onLost={onFail}
            />
          </Suspense>
        </StageBoundary>
      ) : null}
    </div>
  );
}
