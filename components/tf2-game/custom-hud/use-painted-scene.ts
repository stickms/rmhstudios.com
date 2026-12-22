/**
 * Keeps a canvas showing a menu's scene, its 3D models included: painted again when the scene changes or a
 * texture arrives, and each frame only while a model moves. The 3D code loads with the first scene that
 * has a model. Gives the names of the model panels whose model could not be had.
 */

import { useEffect, useLayoutEffect, useReducer, useRef, useState, type RefObject } from 'react';
import { gameSurfaceDpr } from '@/lib/display-scale';
import { motionStill } from '@/lib/core/motion-still';
import { ScenePainter, modelNodes, type PanelShows } from '@/lib/tf2-game/render/panels/scene-painter';
import type { ModelView } from '@/lib/tf2-game/render/panels/panel-stage';
import type { ImageStore } from '@/lib/tf2-hud/assets/images';
import type { Scene } from '@/lib/tf2-hud/scene/types';

type View = typeof ModelView;
const NONE: PanelShows = {};
const NO_NAMES: ReadonlySet<string> = new Set();

export function usePaintedScene(
  ref: RefObject<HTMLCanvasElement | null>,
  { scene, images, listeners, shows = NONE }: { scene: Scene; images: ImageStore; listeners: Set<() => void>; shows?: PanelShows },
): ReadonlySet<string> {
  const [arrived, bump] = useReducer((n: number) => n + 1, 0);
  const [View, setView] = useState<{ make: View } | null>(null);
  const [missing, setMissing] = useState<ReadonlySet<string>>(NO_NAMES);
  const painter = useRef<ScenePainter | null>(null);
  useEffect(() => {
    listeners.add(bump);
    return () => {
      listeners.delete(bump);
    };
  }, [listeners]);
  useEffect(
    () => () => {
      painter.current?.dispose();
      painter.current = null;
    },
    [],
  );
  const wanted = !View && modelNodes(scene, shows).length > 0;
  useEffect(() => {
    if (!wanted) return undefined;
    let alive = true;
    void import('@/lib/tf2-game/render/panels/panel-stage').then(
      (m) => alive && setView({ make: m.ModelView }),
      () => undefined,
    );
    return () => {
      alive = false;
    };
  }, [wanted]);
  useLayoutEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    painter.current ??= new ScenePainter(canvas, () => motionStill(), setMissing);
    painter.current.paint(
      { scene, images, shows, dpr: gameSurfaceDpr(window) },
      View ? (spec, changed) => new View.make(spec, changed) : null,
    );
  }, [ref, scene, images, shows, View, arrived]);
  return missing;
}
