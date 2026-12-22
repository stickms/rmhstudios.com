import { describe, expect, it } from 'vitest';
import { parseKv } from '../kv/parse';
import { propsOf } from '../kv/props';
import { modelSpecOf } from '../scene/model-spec';
import { PC_ENV } from '../scheme/cond';

const spec = (block: string, control = 'CModelPanel', conditions = new Set<string>()) => {
  const entry = parseKv(`"P" { ${block} }`).roots[0];
  return modelSpecOf(entry, control, propsOf(entry, { env: PC_ENV }), { env: PC_ENV, conditions });
};

describe('the 3D model a panel file asks for', () => {
  it('reads the model, its place and its animations', () => {
    const s = spec(`"fov" "20" "model" { "modelname" "models\\\\vgui\\\\UI_team01.mdl" "skin" "2" "origin_x" "260" "origin_z" "-39"
      "angles_y" "190" "spotlight" "1"
      "animation" { "name" "idle" "sequence" "Idle" } "animation" { "name" "hover" "sequence" "Open" "default" "1" } }`)!;
    expect(s).toMatchObject({ fov: 20, wideFov: false, origin: [260, 5, -39], angles: [0, 190, 0], skin: 2, spotlight: true });
    expect(s.model).toMatch(/^models\/+vgui\/+ui_team01\.mdl$/);
    expect(s.sequences).toEqual({ idle: 'idle', hover: 'open' });
    expect(s.plays).toBe('open');
  });

  it('prefers what the code sets on the panel, and the block for a screen’s shape', () => {
    const wide = `"modelname" "b.mdl" "skin" "1" "model" { "modelname" "a.mdl" "origin_x" "100" "if_wider" { "origin_x" "140" } }`;
    expect(spec(wide)).toMatchObject({ model: 'b.mdl', skin: 1, origin: [100, 5, 5] });
    expect(spec(wide, 'CModelPanel', new Set(['if_wider']))!.origin[0]).toBe(140);
  });

  it('takes a base model panel’s angle across, and its light', () => {
    const s = spec(
      `"model" { "modelname" "a.mdl" } "lights" { "default" { "name" "directional" "color" "1 .9 .9" "direction" "0 0 -1" } }`,
      'CModelImagePanel',
    )!;
    expect(s).toMatchObject({ fov: 30, wideFov: true, light: { direction: [0, 0, -1], color: [1, 0.9, 0.9] } });
  });

  it('is nothing for a panel without a model', () => {
    expect(spec(`"wide" "10"`)).toBeUndefined();
  });
});
