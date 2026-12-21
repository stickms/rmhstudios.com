/**
 * What the HUD's files have on screen right now, for the HUD editor's live mode: every canvas that draws a
 * scene says so here, and `pickDrawn` answers which panel is under a point of the page. Nothing is recorded
 * per frame: a layer is asked for its scene only when somebody picks.
 */

import { hitTest } from '@/lib/tf2-hud/scene/build';
import type { PanelNode, Scene } from '@/lib/tf2-hud/scene/types';

export interface DrawnLayer {
  /** The canvas the scene is painted on. */
  el: HTMLElement;
  /** Its scene now, and where the scene's corner sits on the canvas (CSS px). */
  read(): { scene: Scene; x: number; y: number } | null;
  /** Higher is in front. */
  z: number;
}

const layers = new Set<DrawnLayer>();

export function addDrawn(layer: DrawnLayer): () => void {
  layers.add(layer);
  return () => {
    layers.delete(layer);
  };
}

export interface Picked {
  node: PanelNode;
  /** The panel's box on the page (client px). */
  box: { x: number; y: number; w: number; h: number };
}

/** The front-most panel at a point of the page (client px), or null. */
export function pickDrawn(clientX: number, clientY: number): Picked | null {
  for (const layer of [...layers].reverse().sort((a, b) => b.z - a.z)) {
    const now = layer.read();
    const r = layer.el.getBoundingClientRect();
    if (!now || r.width < 1 || r.height < 1) continue;
    // The stage may be drawn scaled down: the scene is in the canvas's own px.
    const k = r.width / Math.max(1, layer.el.clientWidth);
    // What paints something first: an empty container over a label is not what the eye is on.
    const x = (clientX - r.left) / k - now.x;
    const y = (clientY - r.top) / k - now.y;
    const node = hitTest({ ...now.scene, nodes: now.scene.nodes.filter((n) => n.ops.length > 0) }, x, y);
    if (!node) continue;
    return {
      node,
      box: {
        x: r.left + (now.x + node.rect.x) * k,
        y: r.top + (now.y + node.rect.y) * k,
        w: node.rect.w * k,
        h: node.rect.h * k,
      },
    };
  }
  return null;
}
