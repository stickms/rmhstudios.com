/**
 * What the stage gives the scene inside its canvas. Three-free, so `Scene.tsx` and the scenes can share the types.
 *
 * ```tsx
 * export default function MyScene(props: SceneProps & { tone: 'paper' | 'deep' }) {
 *   const ctx = useScene();
 *   useFrame((_, dt) => {
 *     const t = ctx.tape();                 // tapeStore.get(): progress, stacks[id].p, ...
 *     group.current.rotation.y = ctx.pointer.x * 0.17;
 *     if (stillEasing) ctx.invalidate();    // ask for one more frame
 *   });
 *   return <group ref={group}>...</group>;
 * }
 * ```
 */
import { createContext, useContext } from 'react';
import type { TapeState } from '../tape/store';

export interface ScenePointer {
  /** The pointer over the host, eased: -1 at the host's left edge to 1 at its right (physical, under RTL too); 0 when it is away. */
  readonly x: number;
  /** -1 at the bottom edge to 1 at the top (three's convention); 0 when it is away. */
  readonly y: number;
}

export interface SceneContextValue {
  /** Live and mutated in place every tick: read it inside `useFrame`, never in render. */
  pointer: ScenePointer;
  /** True while the host is on screen. Read it inside `useFrame`. */
  readonly visible: boolean;
  /** The tape's state now (`tapeStore.get()`). */
  tape: () => TapeState;
  /**
   * Ask for another frame. The stage draws it on the next `gsap.ticker` tick, and only while the host is on
   * screen: call it from `useFrame` for as long as something is still settling or idling.
   */
  invalidate: () => void;
}

/** Props every scene component receives from `<Scene sceneProps>`, plus the scene's own. */
export interface SceneProps {
  /** The scene's name from `<Scene name>` (for debugging and data attributes). */
  sceneName?: string;
}

const OFF: SceneContextValue = {
  pointer: { x: 0, y: 0 },
  visible: false,
  tape: () => ({ pos: 0, max: 0, progress: 0, viewport: 0, moving: false, atEnd: false, stacks: {} }),
  invalidate: () => {},
};

export const SceneContext = createContext<SceneContextValue>(OFF);

/** The stage's context, inside a scene. */
export function useScene(): SceneContextValue {
  return useContext(SceneContext);
}
