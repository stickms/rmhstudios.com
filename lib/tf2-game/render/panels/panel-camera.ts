/**
 * The camera and light TF2's menus put in front of a model (`CModelPanel::Paint`, `CBaseModelPanel` over
 * `CPotteryWheelPanel`): it stands at the origin looking along +X, and the model is placed before it. Pure.
 */

import type { ModelSpec } from '@/lib/tf2-hud/scene/types';

const D2R = Math.PI / 180;
/** `VIEW_NEARZ` and the panel's far plane, Source units. */
export const PANEL_NEAR = 3;
export const PANEL_FAR = 1000;

/** The vertical field of view (degrees) of a panel `aspect` (width over height) wide. */
export function panelVerticalFov(spec: Pick<ModelSpec, 'fov' | 'wideFov'>, aspect: number): number {
  const half = Math.tan((spec.fov * D2R) / 2);
  // `CModelPanel` widens the angle with the panel (`ScaleFOVByWidthRatio` over 4:3), so what is left of it
  // from top to bottom is a 4:3 view's; `CBaseModelPanel` uses its angle across, whatever the shape.
  return (2 * Math.atan(half / (spec.wideFov ? aspect : 4 / 3))) / D2R;
}

/** Where the model stands: `CModelPanel` moves players a little on shapes other than 4:3. */
export function panelOrigin(spec: ModelSpec, model: string, aspect: number): [number, number, number] {
  const [x, y, z] = spec.origin;
  const ratio = aspect / (4 / 3);
  const nudge = spec.wideFov || !model.includes('models/player/') ? 0 : ratio > 1.05 ? -60 : ratio < 0.95 ? 15 : 0;
  return [x + nudge, y, z];
}

export interface PanelLight {
  /** Every side of the ambient cube. */
  ambient: number;
  /** The way to the light, Source axes, and its colour. */
  to: [number, number, number];
  color: readonly [number, number, number];
}

const unit = (x: number, y: number, z: number): [number, number, number] => {
  const n = Math.hypot(x, y, z) || 1;
  return [x / n, y / n, z / n];
};

/** The panel's light on a model `tall` units high standing at `at`. */
export function panelLight(spec: ModelSpec, at: readonly [number, number, number], tall: number): PanelLight {
  if (spec.light) {
    const [x, y, z] = spec.light.direction;
    return { ambient: 0.4, to: unit(-x, -y, -z), color: spec.light.color };
  }
  // The spotlight hangs 200 over the camera and points three quarters up the model, whose every part is
  // well inside its cone: from there it is one direction.
  if (spec.spotlight) return { ambient: 0.4, to: unit(-at[0], -at[1], 200 - at[2] - tall * 0.75), color: [1, 1, 1] };
  return spec.wideFov
    ? { ambient: 0.4, to: [0, 0, 1], color: [1, 1, 1] }
    : { ambient: 0.4, to: [0, 0, 1], color: [0, 0, 0] };
}
