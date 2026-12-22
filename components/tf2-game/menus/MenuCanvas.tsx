/**
 * Paints a menu scene (the HUD editor's painter, lib/tf2-hud/scene/paint.ts) on a canvas of the given
 * CSS size, and again when a texture it names arrives; frame by frame only while a 3D model in it moves
 * (use-painted-scene.ts). Decoration only: the menus lay real buttons over it.
 */

import { useEffect, useRef, type CSSProperties } from 'react';
import type { ImageStore } from '@/lib/tf2-hud/assets/images';
import { addDrawn } from '@/lib/tf2-game/client/custom-hud/drawn';
import type { PanelShows } from '@/lib/tf2-game/render/panels/scene-painter';
import type { Scene } from '@/lib/tf2-hud/scene/types';
import { usePaintedScene } from '../custom-hud/use-painted-scene';

export default function MenuCanvas({
  scene,
  images,
  listeners,
  width,
  height,
  className,
  style,
  z,
  shows,
}: {
  scene: Scene;
  images: ImageStore;
  listeners: Set<() => void>;
  width: number;
  height: number;
  className?: string;
  style?: CSSProperties;
  /** Drawn from the player's HUD, at this depth: its panels can be picked (custom-hud/drawn.ts). */
  z?: number;
  /** What its 3D model panels show, over what the file says. */
  shows?: PanelShows;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const sceneRef = useRef(scene);
  sceneRef.current = scene;
  useEffect(() => {
    const el = ref.current;
    return el && z !== undefined ? addDrawn({ el, z, read: () => ({ scene: sceneRef.current, x: 0, y: 0 }) }) : undefined;
  }, [z]);
  usePaintedScene(ref, { scene, images, listeners, shows });
  return (
    <canvas
      ref={ref}
      className={className}
      style={{
        width,
        height,
        ...style,
      }}
      aria-hidden="true"
    />
  );
}
