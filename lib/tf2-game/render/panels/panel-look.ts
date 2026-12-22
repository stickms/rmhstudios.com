/**
 * How a menu model's materials are drawn, on top of what every model gets (model-material.ts):
 *
 *   - `$color2`, which gives each of the medal's metals and enamels its colour over one shared texture;
 *   - while a texture is not published (scripts/tf2-game/models.py marks the material `missing`), the
 *     model's shape in the colour of the thing it is. The room and the doors of the menus are painted on
 *     their textures alone, light included, so their colours are here.
 */

import { Color, type Material, SRGBColorSpace, Vector3, Vector4 } from 'three';
import type { MaterialTemplate, ModelMaterialExtras } from '../entities/model-material';

const rgb = (r: number, g: number, b: number): Color => new Color().setRGB(r / 255, g / 255, b / 255, SRGBColorSpace);

const BLU = rgb(88, 133, 162);
const RED = rgb(184, 56, 59);
/** By the material's name, then by the model's: TF2's brown rooms, team doors and film screen. */
const SURFACES: ReadonlyArray<[RegExp, Color]> = [
  [/wall/, rgb(84, 73, 60)],
  // Chalk is written on this one.
  [/blackboard/, rgb(46, 44, 40)],
  [/filmscreen_dark/, rgb(20, 19, 18)],
  [/filmscreen/, rgb(196, 188, 170)],
  [/class_select/, rgb(52, 45, 38)],
  [/tv_/, rgb(150, 190, 200)],
  [/_blue/, BLU],
  [/_red/, RED],
];
const MODELS: ReadonlyArray<[RegExp, Color]> = [
  [/_blue\.mdl$/, BLU],
  [/_red\.mdl$/, RED],
  [/_random\.mdl$|arenadoor/, rgb(150, 128, 92)],
  [/_spectate\.mdl$/, rgb(120, 106, 84)],
];
/** The Competitive medal's parts, whose colours are all in their textures. */
const MEDAL: ReadonlyArray<[RegExp, Color]> = [
  [/_bronze/, rgb(158, 104, 62)],
  [/_silver/, rgb(172, 178, 186)],
  [/_gold/, rgb(208, 164, 66)],
  [/brassknuckles|skullcrown/, rgb(190, 150, 70)],
  [/knife|pistol|rifles/, rgb(150, 154, 160)],
  [/_box/, rgb(54, 48, 44)],
  [/_logo/, rgb(80, 86, 96)],
  [/_laurels/, rgb(82, 118, 62)],
  [/_metal/, rgb(98, 102, 110)],
];
/** The signs over the doors, which carry black words. */
const OTHER = rgb(160, 140, 110);

const first = (list: ReadonlyArray<[RegExp, Color]>, name: string): Color | undefined => list.find(([re]) => re.test(name))?.[1];

/** The template a menu draws `t` with; `source` is the glTF material it came from. */
export function panelLook(model: string, t: MaterialTemplate, source?: Material): MaterialTemplate {
  const metal = /badge/.test(model);
  const plain = !t.uniforms.uHasMap.value;
  const tint = ((source?.userData ?? {}) as ModelMaterialExtras).color2;
  if (!plain && !metal) return t;
  const defines = { ...t.defines };
  // The medal's glow is `$selfIllumFresnel`, which the model material has no notion of: its alpha is the
  // shine's mask, not a lamp.
  delete defines.SELFILLUM;
  const uniforms: MaterialTemplate['uniforms'] = { ...t.uniforms };
  if (metal && tint?.length === 3) uniforms.uColor = { value: new Color().setRGB(tint[0], tint[1], tint[2], SRGBColorSpace) };
  if (plain) {
    if (metal) {
      if (!tint) uniforms.uColor = { value: (first(MEDAL, t.name.toLowerCase()) ?? OTHER).clone() };
      uniforms.uPhong = { value: new Vector4(18, 1.6, 0, 1) };
      uniforms.uFresnel = { value: new Vector3(0.7, 0.8, 1) };
      // A light's glow is all in its texture: without it, the card it is painted on adds nothing.
    } else if (t.additive) uniforms.uColor = { value: new Color(0, 0, 0) };
    else uniforms.uColor = { value: (first(SURFACES, t.name.toLowerCase()) ?? first(MODELS, model) ?? OTHER).clone() };
  }
  return { ...t, defines, uniforms };
}
