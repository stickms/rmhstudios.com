/** What VGUI draws by its own rules, whatever the file says: buttons, tick boxes, text boxes, pictures, paint order. */
import { describe, expect, it } from 'vitest';
import { materialInfo, parseVmt } from '../assets/vmt';
import { buildScene, paintOrder, TEXT_KEY, type SceneContext } from '../scene/build';
import type { DrawOp } from '../scene/types';
import { PC_ENV } from '../scheme/cond';
import { parseScheme } from '../scheme/scheme';

const FILE = 'resource/ui/a.res';
const scene = (panels: string, over: Partial<SceneContext> = {}) =>
  buildScene(
    {
      readText: (p) => (p === FILE ? `"a.res" { "Frame" { "ControlName" "EditablePanel" "wide" "640" "tall" "480" "visible" "1" } ${panels} }` : undefined),
      scheme: parseScheme('"Scheme" { "Colors" {} "Fonts" {} }', PC_ENV),
      env: PC_ENV,
      screen: { w: 640, h: 480 },
      minmode: false,
      showHidden: false,
      forceShown: new Set(),
      forceHidden: new Set(),
      vars: new Map(),
      strings: new Map(),
      progress: 0.5,
      ...over,
    },
    [FILE],
  );
const ops = <T extends DrawOp['t']>(panels: string, t: T, over: Partial<SceneContext> = {}) =>
  scene(panels, over).nodes.flatMap((n) => n.ops.filter((o): o is Extract<DrawOp, { t: T }> => o.t === t));

const box = (align: string) =>
  `"C" { "ControlName" "CheckButton" "wide" "200" "tall" "20" "visible" "1" "labeltext" "On" "textAlignment" "${align}" }`;

describe('controls', () => {
  it('a button’s words start six units in unless its file says otherwise; a label’s do not', () => {
    const words = (control: string, more = '') =>
      ops(`"B" { "ControlName" "${control}" "wide" "100" "tall" "20" "visible" "1" "labeltext" "hi" ${more} }`, 'text')[0].insetX;
    expect(words('CExButton')).toBe(6);
    expect(words('CExButton', '"textinsetx" "20"')).toBe(20);
    expect(words('Label')).toBe(0);
  });

  it('a tick box moves with its label’s alignment', () => {
    const x = (align: string) => ops(box(align), 'text')[0].rect.x;
    expect(x('west')).toBeLessThan(x('center'));
    expect(x('center')).toBeLessThan(x('east'));
  });

  it('a text box shows what the game put in it', () => {
    const entry = '"T" { "ControlName" "TextEntry" "wide" "100" "tall" "20" "visible" "1" }';
    const typed = ops(entry, 'text', { overridesFor: (_f, p) => (p.at(-1) === 'T' ? { [TEXT_KEY]: 'hello' } : undefined) });
    expect(typed.map((o) => o.text)).toEqual(['hello']);
  });

  it('a picture tiles only while it is not scaled', () => {
    const tile = (more: string) =>
      ops(`"I" { "ControlName" "ImagePanel" "wide" "100" "tall" "20" "visible" "1" "image" "x" ${more} }`, 'image')[0].tile;
    expect(tile('"tileImage" "1"')).toBe('both');
    expect(tile('"tileHorizontally" "1"')).toBe('x');
    expect(tile('"tileImage" "1" "scaleImage" "1"')).toBeUndefined();
  });

  it('a block with no class is told by its keys', () => {
    const kind = (keys: string) => scene(`"P" { "wide" "10" "tall" "10" "visible" "1" ${keys} }`).nodes.find((n) => n.name === 'P')!.control;
    expect(kind('"image" "x"')).toBe('ImagePanel');
    expect(kind('"labeltext" "x"')).toBe('Label');
    expect(kind('"labeltext" "x" "command" "y"')).toBe('CExButton');
  });

  it('$vertexalpha blends a texture', () => {
    expect(materialInfo(parseVmt('"UnlitGeneric" { "$vertexalpha" 1 }')!).usesAlpha).toBe(true);
    expect(materialInfo(parseVmt('"UnlitGeneric" { }')!).usesAlpha).toBe(false);
  });
});

describe('paint order', () => {
  it('puts the disguise over the class and health panels, and leaves the rest to zpos', () => {
    const files = ['disguisestatuspanel', 'hudplayerclass', 'hudplayerhealth', 'hudammoweapons', 'top'].map((f) => `resource/ui/${f}.res`);
    const groups = [0, 1, 2, 0, 9].map((z, order) => ({ z, order }));
    const sorted = [...groups].sort(paintOrder(files, groups)).map((g) => files[g.order].slice(12, -4));
    expect(sorted).toEqual(['hudammoweapons', 'hudplayerclass', 'hudplayerhealth', 'disguisestatuspanel', 'top']);
  });
});
