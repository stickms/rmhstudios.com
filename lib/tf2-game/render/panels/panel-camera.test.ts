import { describe, expect, it } from 'vitest';
import type { ModelSpec } from '@/lib/tf2-hud/scene/types';
import { panelLight, panelOrigin, panelVerticalFov } from './panel-camera';

const spec: ModelSpec = { model: 'a.mdl', fov: 40, wideFov: false, origin: [200, 0, -40], angles: [0, 0, 0], skin: 0, spotlight: false, sequences: {} };

describe('the camera of a menu’s model panel', () => {
  it('keeps a model the same height in a wide panel, but for a base model panel, whose angle is across', () => {
    const tall = (aspect: number, wideFov = false) => panelVerticalFov({ fov: 40, wideFov }, aspect);
    expect(tall(2)).toBeCloseTo(tall(1), 6);
    expect(tall(4 / 3, true)).toBeCloseTo(tall(4 / 3), 6);
    expect(tall(1, true)).toBeCloseTo(40, 6);
    expect(tall(2, true)).toBeLessThan(tall(1, true));
  });

  it('moves only players, and only off 4:3', () => {
    const x = (model: string, aspect: number) => panelOrigin(spec, model, aspect)[0];
    expect([x('models/player/scout.mdl', 16 / 9), x('models/player/scout.mdl', 4 / 3), x('models/player/scout.mdl', 1)]).toEqual([140, 200, 215]);
    expect(x('models/vgui/ui_team01.mdl', 16 / 9)).toBe(200);
  });

  it('lights from the file’s light, or the spotlight over the camera', () => {
    expect(panelLight({ ...spec, light: { direction: [0, 0, -1], color: [1, 0.5, 0] } }, [0, 0, 0], 80)).toMatchObject({ to: [-0, -0, 1], color: [1, 0.5, 0] });
    const [x, , z] = panelLight({ ...spec, spotlight: true }, [200, 0, -40], 80).to;
    expect(x).toBeLessThan(0);
    expect(z).toBeGreaterThan(0);
  });
});
