/**
 * The react-three-fiber stage under one `<Scene>`: lazy (only `Scene.tsx` imports it, through `lazy()`), so three
 * and fiber load when a host first nears the screen.
 *
 * - `<Canvas frameloop="demand">`: nothing draws unless asked. Frames are asked for from `gsap.ticker` only while
 *   the host is on screen, the tab is visible and something changed: the tape moved (any `tapeStore` update), the
 *   eased pointer is still travelling, or the scene called `invalidate()` (it is settling or idling).
 * - `dpr` 1 to 1.5, transparent, antialiased, over the panel's own ground.
 * - A lost context hands back to the still (`onLost`); unmounting releases the context (fiber forces the loss).
 */
import { Suspense, createElement, lazy, useEffect, useMemo, useRef } from 'react';
import type { ComponentType, MutableRefObject, RefObject } from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { gsap } from '../tape/gsap';
import { tapeStore } from '../tape/store';
import { SceneContext } from './context';
import type { SceneContextValue, SceneProps } from './context';
import { easePointer, pointerIn } from './pointer';

type Loader<P> = () => Promise<{ default: ComponentType<P & SceneProps> }>;

// One lazy component per loader, so a re-render never re-creates (and re-suspends) the scene.
const lazies = new WeakMap<Loader<never>, ComponentType<never>>();
function lazyScene<P>(load: Loader<P>): ComponentType<P & SceneProps> {
  let made = lazies.get(load as Loader<never>) as ComponentType<P & SceneProps> | undefined;
  if (!made) {
    made = lazy(load);
    lazies.set(load as Loader<never>, made as ComponentType<never>);
  }
  return made;
}

export interface StageProps<P> {
  host: RefObject<HTMLDivElement | null>;
  visible: MutableRefObject<boolean>;
  load: Loader<P>;
  sceneProps: P & SceneProps;
  onReady: () => void;
  onLost: () => void;
}

/** Reports once the scene's first two frames have drawn (the first can be empty while materials compile). */
function FirstFrame({ onReady }: { onReady: () => void }) {
  const drawn = useRef(0);
  const invalidate = useThree((s) => s.invalidate);
  useEffect(() => {
    invalidate();
  }, [invalidate]);
  useFrame(() => {
    if (drawn.current >= 2) return;
    drawn.current += 1;
    if (drawn.current === 2) onReady();
    else invalidate();
  });
  return null;
}

export default function Stage<P>({ host, visible, load, sceneProps, onReady, onLost }: StageProps<P>) {
  const invalidateRef = useRef<(() => void) | null>(null);
  const want = useRef(true);
  const leaving = useRef(false);
  const pointer = useRef({ x: 0, y: 0 });
  const target = useRef({ x: 0, y: 0 });

  const ctx = useMemo<SceneContextValue>(
    () => ({
      pointer: pointer.current,
      get visible() {
        return visible.current;
      },
      tape: () => tapeStore.get(),
      invalidate: () => {
        want.current = true;
      },
    }),
    [visible],
  );

  // The pointer over the host, as a target the ticker eases toward.
  useEffect(() => {
    const onMove = (e: PointerEvent) => {
      const el = host.current;
      if (!el) return;
      const next = pointerIn(el.getBoundingClientRect(), e.clientX, e.clientY);
      target.current.x = next.x;
      target.current.y = next.y;
    };
    const onLeave = () => {
      target.current.x = 0;
      target.current.y = 0;
    };
    document.addEventListener('pointermove', onMove, { passive: true });
    document.documentElement.addEventListener('pointerleave', onLeave);
    return () => {
      document.removeEventListener('pointermove', onMove);
      document.documentElement.removeEventListener('pointerleave', onLeave);
    };
  }, [host]);

  // The only clock: gsap's ticker asks fiber for a frame when something changed and the host can be seen.
  useEffect(() => {
    let lastTape = tapeStore.get();
    const tick = (_time: number, deltaMs: number) => {
      if (!visible.current || document.hidden) return;
      let dirty = want.current;
      const tape = tapeStore.get();
      if (tape !== lastTape) {
        lastTape = tape;
        dirty = true;
      }
      if (easePointer(pointer.current, target.current, deltaMs)) dirty = true;
      if (!dirty) return;
      want.current = false;
      invalidateRef.current?.();
    };
    gsap.ticker.add(tick);
    return () => gsap.ticker.remove(tick);
  }, [visible]);

  useEffect(
    () => () => {
      // Unmounting forces a context loss on purpose: that one is not a failure.
      leaving.current = true;
    },
    [],
  );

  return (
    <Canvas
      className="rc-scene-canvas"
      aria-hidden="true"
      frameloop="demand"
      dpr={[1, 1.5]}
      gl={{ antialias: true, alpha: true, powerPreference: 'high-performance' }}
      // The scenes take no pointer events of their own: the page under them keeps its links and selection.
      style={{ position: 'absolute', inset: 0, pointerEvents: 'none' }}
      onCreated={(state) => {
        state.gl.setClearColor(0x000000, 0);
        invalidateRef.current = () => state.invalidate();
        state.gl.domElement.setAttribute('aria-hidden', 'true');
        state.gl.domElement.addEventListener('webglcontextlost', (e) => {
          if (leaving.current) return;
          e.preventDefault();
          onLost();
        });
      }}
    >
      <SceneContext.Provider value={ctx}>
        <Suspense fallback={null}>
          {/* The loader's lazy component is cached per loader (lazyScene), so this is the same type every render. */}
          {createElement(lazyScene(load), sceneProps)}
          <FirstFrame onReady={onReady} />
        </Suspense>
      </SceneContext.Provider>
    </Canvas>
  );
}
