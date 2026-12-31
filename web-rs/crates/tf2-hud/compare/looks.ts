/** What a HUD looks like before it is painted: textures, materials, fonts and colours, and what the assistant is told. */
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { panelContext, problemContext, schemeContext } from '@/lib/tf2-hud/ai-context';
import { applyChanges, excerptForAi, offeredHudPaths, parseChanges, validateSelection } from '@/lib/tf2-hud/ai-core';
import { distanceFieldOf } from '@/lib/tf2-hud/assets/distance-field';
import { syncCustomFonts } from '@/lib/tf2-hud/assets/font-sync';
import { baselineOf, emSize, fontCss, fontFamilyFor, fontGroups, fontStatus } from '@/lib/tf2-hud/assets/fonts';
import { ImageStore } from '@/lib/tf2-hud/assets/images';
import { readFontCell, readFontNames } from '@/lib/tf2-hud/assets/ttf-names';
import { materialInfo, parseVmt } from '@/lib/tf2-hud/assets/vmt';
import { decodeVtf } from '@/lib/tf2-hud/assets/vtf';
import { contrast, hsvToRgb, over, parseColorInput, rgbToHsv, toHex, toVguiLiteral } from '@/lib/tf2-hud/color';
import {
  colorSlots,
  colorUsage,
  describeColor,
  isColorProp,
  suggestedColorKey,
  wouldCycle,
} from '@/lib/tf2-hud/color-vars';
import { valueCompletions } from '@/lib/tf2-hud/kv/completions';
import { parseKv } from '@/lib/tf2-hud/kv/parse';
import { propsFromMap, propsOf, type Props } from '@/lib/tf2-hud/kv/props';
import { kvPathOf, kvWalk } from '@/lib/tf2-hud/kv/query';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { Case } from '../../../../scripts/web-rs/compare';
import { FILES, PANELS, base, dice } from './base';

export const KEPT = 195;
const PUBLIC = join(import.meta.dirname, '../../../../public');
const BASE = join(PUBLIC, 'tf2-hud/base');
const list = (folder: string, ending: RegExp) =>
  readdirSync(join(PUBLIC, folder), { recursive: true, encoding: 'utf8' })
    .filter((path) => ending.test(path))
    .sort()
    .map((path) => `${folder}/${path}`);
const VTFS = list('tf2-hud/base', /\.vtf$/);
const FONTS = [...list('tf2-hud/fonts', /\.ttf$/), ...list('fonts/og', /\.ttf$/)];
const VMTS = FILES.filter((path) => path.endsWith('.vmt'));
const SCHEME = 'resource/clientscheme.res';
const scheme = parseScheme(base(SCHEME)!, PC_ENV);
type Dice = ReturnType<typeof dice>;

function hash(data: ArrayLike<number>): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < data.length; i++) h = Math.imul(h ^ data[i]!, 0x01000193);
  return h >>> 0;
}
const near = (n: number) => Math.round(n * 1e6) / 1e6;
/** A character cut in two is dropped by Rust and half kept by script. */
const whole = <T>(value: T): T =>
  JSON.parse(
    JSON.stringify(value).replace(/(?<!\\u[dD][89abAB]..)\\u[dD][89abAB][0-9a-fA-F]{2}(?!\\u[dD][c-fC-F])/g, ''),
  ) as T;

/** A file with some bytes changed and perhaps its end gone, as the Rust side does it too. */
function harm(d: Dice, bytes: Uint8Array, head: number) {
  const put: [number, number][] = [];
  for (let i = d.upTo(5); i > 0; i--)
    put.push([d.upTo(Math.min(head, bytes.length)), d.pick([0, 1, 2, 3, 8, 13, 15, 32, 127, 255, d.upTo(256)])]);
  const cut = d.next() < 0.4 ? d.upTo(d.next() < 0.5 ? 200 : bytes.length) : bytes.length;
  const out = bytes.slice(0, cut);
  for (const [at, value] of put) if (at < out.length) out[at] = value;
  return { put, cut, out };
}

const decoded = (bytes: Uint8Array, frame: number) => {
  const img = decodeVtf(bytes, { frame });
  return img && { size: [img.width, img.height], frames: [img.frames, img.frame], hash: hash(img.data) };
};

/** A texture of any format, with its smaller copies, frames and thumbnail. */
function texture(d: Dice, few: boolean): Uint8Array {
  const [w, h, frames, mips] = [1 + d.upTo(9), 1 + d.upTo(9), 1 + d.upTo(3), 1 + d.upTo(4)];
  const listed = d.next() < 0.5;
  const bytes = new Uint8Array(100 + d.upTo(few ? 260 : 1400));
  for (let i = 80; i < bytes.length; i++) bytes[i] = d.upTo(256);
  const v = new DataView(bytes.buffer);
  v.setUint32(0, 0x56544600);
  v.setUint32(4, 7, true);
  v.setUint32(8, listed ? 3 + d.upTo(3) : 2, true);
  v.setUint32(12, 80, true);
  v.setUint16(16, w, true);
  v.setUint16(18, h, true);
  v.setUint16(24, frames, true);
  v.setInt32(52, d.upTo(24) - 1, true);
  v.setUint8(56, mips);
  v.setInt32(57, d.pick([13, -1, 0]), true);
  v.setUint8(61, d.upTo(9));
  v.setUint8(62, d.upTo(9));
  if (listed) {
    v.setUint32(68, 1 + d.upTo(3), true);
    if (d.next() < 0.8) bytes.set([0x30, 0, 0, 0, 96 + d.upTo(5), 0, 0, 0], 80 + 8 * d.upTo(2));
  }
  return bytes;
}

// What the browser gives, for the code that asks it.
Object.assign(globalThis, {
  ImageData: class {
    constructor(
      readonly data: Uint8ClampedArray,
      readonly width: number,
      readonly height: number,
    ) {}
  },
  createImageBitmap: async (from: Blob | { data: Uint8ClampedArray; width: number; height: number }) => {
    if (from instanceof Blob) {
      const text = await from.text();
      if (!text.startsWith('good')) throw new Error('no picture');
      return { width: text.length, height: 1, type: from.type };
    }
    return { width: from.width, height: from.height, hash: hash(from.data) };
  },
  FontFace: class {
    load = async () => undefined;
  },
  document: { fonts: { add: () => undefined } },
});

const VMT_KEYS = [
  '$basetexture',
  '$color',
  '$alpha',
  '$additive',
  '$translucent',
  '$vertexalpha',
  '$alphatest',
  '$alphatestreference',
  '$frame',
  '$distancealpha',
  '$softedges',
  '$edgesoftnessstart',
  '$edgesoftnessend',
  '$scaleedgesoftnessbasedonscreenres',
  '$outline',
  '$outlinecolor',
  '$outlinealpha',
  '$outlinestart0',
  '$outlinestart1',
  '$outlineend0',
  '$outlineend1',
  '$scaleoutlinesoftnessbasedonscreenres',
  '$distancealphafromdetail',
  '$detail',
  '$glow',
  '$glowcolor',
  '$glowalpha',
  '$glowstart',
  '$glowend',
  '$glowx',
  '$glowy',
];
const VMT_VALUES = [
  '1',
  '0',
  '',
  ' ',
  'true',
  'Yes',
  '0.5',
  '-0.25',
  '.75',
  '1.5',
  '[1 0.5 0]',
  '{10 20 300}',
  '0.2 .4 -1',
  '1.2.3-4',
  '[1 2',
  'x',
  '0.45',
  '0.6',
  '1e999',
  '2',
];
const PATHS = [
  'hud/team_red',
  'Materials\\\\HUD//health_bg.VMT',
  '/materials/materials/a.vtf',
  'materials/vgui/x.vmt.vmt',
  'A',
  '',
  '//',
  ' b ',
];

/** Small ones, so that many can be drawn. */
const TEXTURES = VTFS.filter((path) => readFileSync(join(PUBLIC, path)).length < 20_000).map((path) =>
  path.slice('tf2-hud/base/materials/'.length, -4),
);

function material(d: Dice): string {
  const own = (n: number) =>
    Array.from({ length: n }, () => {
      const key = d.pick(VMT_KEYS);
      return `"${d.next() < 0.2 ? key.toUpperCase() : key}" "${key === '$basetexture' || key === '$detail' ? d.pick([...PATHS, 'hud/team_red', 'hud/objectives_timepanel_red_bg']) : d.pick(VMT_VALUES)}"`;
    }).join(' ');
  if (d.next() < 0.35)
    return `patch { include "${d.pick([...PATHS, d.pick(VMTS).slice(10)])}" ${d.pick(['insert', 'Replace', 'x'])} { ${own(5)} } replace { ${own(3)} } ${own(1)} }`;
  const usual = d.next() < 0.7 ? `$basetexture ${d.pick(TEXTURES)}` : '';
  const field = d.next() < 0.5 ? `$distancealpha 1 $detail ${d.pick(TEXTURES)}` : '';
  return `${d.pick(['UnlitGeneric', 'UnlitGeneric', '"a" "b" X', '{', 'VertexLitGeneric'])} { ${own(d.upTo(14))} ${usual} ${field} }`;
}

async function picture(d: Dice): Promise<Case> {
  const files: Record<string, string> = {};
  let path = d.pick(VMTS).slice(0, -4);
  const other = d.next();
  if (other < 0.35) {
    path = d.pick(['materials/mine/a', 'materials/Mine/A', 'Materials/mine/a']);
    files['materials/mine/a.vmt'] =
      d.next() < 0.7 ? material(d) : 'patch { include "materials/mine/b.vmt" insert { $alpha 0.5 } }';
    for (const [name, next] of ['bc', 'cd', 'de', 'ef', 'fa'].map((pair) => [...pair])) {
      files[`materials/mine/${name}.vmt`] =
        d.next() < 0.75
          ? `patch { include mine/${next} replace { $alpha 0.${d.upTo(10)} $additive ${d.upTo(2)} } }`
          : material(d);
    }
  } else if (other < 0.5) {
    path = 'materials/mine/P';
    for (const ending of ['png', 'jpg', 'jpeg']) {
      if (d.next() < 0.5) files[`materials/mine/${d.pick(['P', 'p'])}.${ending}`] = d.pick(['good', 'good one', 'bad']);
    }
  } else if (other < 0.6) path = d.pick(VTFS).slice('tf2-hud/base/'.length, -4);
  else if (other < 0.65) path = 'materials/not/there';
  const lookup = (at: string) => {
    if (at in files) return new TextEncoder().encode(files[at]);
    try {
      return new Uint8Array(readFileSync(join(BASE, at)));
    } catch {
      return undefined;
    }
  };
  const store = new ImageStore(lookup, () => undefined);
  store.setLookup(lookup);
  await store.preload([path]);
  const got = store.get(path) as {
    width: number;
    height: number;
    alpha: number;
    additive: boolean;
    bitmap: object;
  } | null;
  return { ask: { picture: path, files }, got: got && { ...got } };
}

const HUES = [
  '#fa0',
  '#FA08',
  '#11223344',
  '#1122334',
  '#12345g',
  'rgba(10, 20, 30, 0.5)',
  'RGB(1 2 3)',
  'rgb(1,2,3/.25)',
  'rgb(1,2,3 / 5)',
  'rgb(1 , 2 ,3,)',
  'rgb(1,,2,3)',
  'rgb (1,2,3)',
  'rgb(1\t2\t3)',
  'rgba(1.5 2.25 300.75)',
  'rgb(1. 2 3)',
  '10 20 30',
  '300 0 0 999',
  ' 1.5\t2 3 4.5 ',
  '1 2',
  '1 2 3 4 5',
  '-1 2 3',
  '1. 2 3',
  'red',
  '',
  '#',
  'rgb()',
];

function hues(d: Dice): Case {
  const one = () => ({ r: d.upTo(256), g: d.upTo(256), b: d.upTo(256), a: d.upTo(256) });
  const [a, b] = [one(), one()];
  const hsv = { h: d.next() * 361, s: d.next(), v: d.next() };
  let text = d.pick(HUES);
  if (d.next() < 0.5)
    text =
      text.slice(0, d.upTo(text.length + 1)) +
      d.pick(['', ' ', ',', '1', '.', ')', '/', '\u00a0']) +
      text.slice(d.upTo(text.length + 1));
  return {
    ask: { hues: text, a: Object.values(a), b: Object.values(b), hsv: Object.values(hsv) },
    got: {
      typed: parseColorInput(text) ?? null,
      hsv: rgbToHsv(a),
      rgb: hsvToRgb(hsv, a.a),
      hex: [toHex(a), toHex(a, true)],
      literal: toVguiLiteral(a),
      over: over(a, b),
      contrast: near(contrast(a, b)),
    },
  };
}

/** The panels of a file, each as the assistant and the colour chips see it. */
function panels(d: Dice, i: number): Case {
  const file = d.pick(PANELS);
  const all: unknown[] = [];
  const block = d.next() < 0.5 ? { name: 'Me\u0001\u0002ters', count: d.upTo(9) } : undefined;
  const strange =
    i % 2
      ? d.pick(['Tan\u0000\n\u0007x', ' ', 'é'.repeat(300), '😀'.repeat(100), 'TanDark', 'LoOp', '1 2 3'])
      : undefined;
  const see = (name: string, control: string, keyPath: string[], props: Props) =>
    all.push([
      colorSlots(props, scheme),
      panelContext({ panel: { name, control, file, keyPath }, props, scheme, block }),
    ]);
  if (strange !== undefined) {
    see(
      strange,
      strange,
      [strange, 'b'],
      propsFromMap(
        Object.fromEntries(['labeltext', 'font', 'xpos', 'fgcolor', 'x_colour'].map((key) => [key, strange])),
      ),
    );
  } else {
    kvWalk(parseKv(base(file)!), (node) => {
      if (node.children && all.length < 40) see(node.key.text, 'Label', kvPathOf(node), propsOf(node, { env: PC_ENV }));
    });
  }
  const value = strange ?? d.pick([...scheme.colors.keys(), ...scheme.base.keys()]);
  const target = d.pick([...scheme.colors.keys()]);
  const [message, line] = [`${value} is "wrong"\n${strange}`, d.upTo(3)];
  return {
    ask: {
      panels: file,
      block: block ? [block.name, block.count] : null,
      strange: strange ?? null,
      value,
      target,
      message,
      line,
    },
    got: whole({
      all,
      described: describeColor(scheme, 'fgcolor', value),
      cycle: [wouldCycle(scheme, target, value), wouldCycle(scheme, value, target)],
      usage: colorUsage(
        value,
        base(SCHEME),
        [file, 'resource/ui/hudplayerhealth.res'].map((path) => ({ path, text: base(path)! })),
      ),
      problem: problemContext({ path: file, code: value, message, line }),
      scheme: schemeContext(message),
    }),
  };
}

const CHANGE_PARTS = {
  file: ['a.res', 'b.res', 'c.res', 7],
  op: ['set', 'set', 'remove', 'delete', null],
  path: [
    ['a'],
    ['a', 'x'],
    ['A', 'b', 'c'],
    ['a', 'new', 'key'],
    [],
    ['a', ''],
    ['a', 1],
    'a',
    ['a', 'q'.repeat(81)],
    Array(9).fill('a'),
    ['a', 'b'],
    ['a', '{'],
    ['x"y'],
  ],
  value: ['1', 'x y', '{', '"', 'a\nb', '', 'v'.repeat(201), '😀'.repeat(100), 5, undefined, '\\'],
};
const TEXTS = [
  'a { x 1 b { c "2" } }\n',
  'a\n{\n\tx\t"1"\n\tb\n\t{\n\t\tc\t2 // two\n\t}\n}\n',
  'a { x 1 b { c',
  'a 5 x"y" 1',
  '',
  '} a { x { } b 1 } }',
];

function changes(d: Dice): Case {
  const list: unknown[] = Array.from({ length: d.next() < 0.05 ? 70 : d.upTo(7) }, () =>
    d.next() < 0.03
      ? d.pick([null, 5, []])
      : Object.fromEntries(Object.entries(CHANGE_PARTS).map(([key, all]) => [key, d.pick(all as unknown[])])),
  );
  const raw = d.next() < 0.03 ? d.pick([{}, 'x', 5]) : list;
  const files = { 'a.res': d.pick(TEXTS), 'b.res': d.pick(TEXTS) };
  const parsed = parseChanges(raw);
  return { ask: { changes: JSON.stringify(raw), files }, got: { parsed, done: applyChanges(files, parsed.changes) } };
}

function excerpt(d: Dice): Case {
  const path = d.pick([SCHEME, d.pick(FILES), 'x/ClientScheme.RES', 'myclientscheme.res']);
  const [part, times] = d.pick<[string, number]>([
    ['Scheme { Colors { a "1 2 3" } BaseSettings 5 }', 1],
    ['Scheme { colors { a', 1],
    ['Scheme { colors { a b } } ', 900],
    ['😀é', 7000],
    [' 😀', 7000],
  ]);
  const text = base(path) ?? part.repeat(times);
  const paths = Array.from({ length: 12 }, () =>
    d.pick([...FILES, 'Resource/UI/a.res', 'resource/ui/.res', 'resource/clientscheme.res', 'SCRIPTS/hudlayout.res']),
  );
  const chosen = d.pick([paths.slice(3).concat(paths), paths.slice(5), [1, paths[0], null], 'x', {}]);
  return {
    ask: { excerpt: path, part, times, paths, chosen: JSON.stringify(chosen) },
    got: {
      text: whole(excerptForAi(path, text)),
      offered: offeredHudPaths(paths),
      chosen: validateSelection(chosen, new Set(paths)),
    },
  };
}

const NAMES = [
  'TF2 Build',
  ' tf2 build ',
  'Verdana',
  'arial black',
  'Segoe UI',
  'tfd',
  'Some "Custom" Face',
  'DM Sans',
  'Geist Mono',
  '__a  b!',
  'IM Fell English',
  'Lucida Console',
  'constructor',
  '__proto__',
];
async function fonts(d: Dice): Promise<Case> {
  const rounds: unknown[] = [];
  const got: unknown[] = [];
  // Sizes that end on half a hundredth, too.
  const [px, weight] = [
    d.pick([12, 13, 20.5, 31, 0.505, 7.125, d.upTo(900) / 8]),
    d.pick([0, 400, 449, 450, 900, 1000, 20, 750]),
  ];
  for (let round = 0; round < 2; round++) {
    const files = Array.from(
      { length: d.upTo(4) },
      () => [`resource/${d.pick(['a', 'B', 'c.d'])}.${d.pick(['ttf', 'OTF', 'txt'])}`, d.pick(FONTS)] as const,
    );
    const given = Array.from({ length: d.upTo(3) }, () => ({
      file: `resource/${d.pick(['A', 'b'])}.${d.pick(['ttf', 'otf'])}`,
      name: d.pick([...NAMES, '', undefined]),
    }));
    const bytes = new Map(files.map(([path, from]) => [path, new Uint8Array(readFileSync(join(PUBLIC, from)))]));
    const changed = await syncCustomFonts(bytes, { ...scheme, customFontFiles: given });
    rounds.push({ files: [...new Map(files)], given });
    got.push({
      changed,
      custom: fontGroups().custom,
      all: NAMES.map((name) => [
        fontFamilyFor(name),
        fontCss(name, px, weight, round === 1),
        emSize(name, px),
        baselineOf(name, px),
        fontStatus(name, (n) => n.length % 2 === 0),
      ]),
    });
  }
  await syncCustomFonts(new Map(), scheme);
  const nameless = (value: unknown) =>
    JSON.parse(JSON.stringify(value).replace(/(tf2hud-[a-z0-9-]*-)\d+/g, '$1')) as unknown;
  return {
    ask: { fonts: rounds, px, weight, names: NAMES },
    got: { rounds: nameless(got), groups: [fontGroups().bundled, fontGroups().system] },
  };
}

const KEYS = [
  'ControlName',
  'textAlignment',
  'VISIBLE',
  'PaintBackgroundType',
  'font',
  'myfont',
  'fgcolor',
  'bgcolor_override',
  'Colour',
  'border',
  'border_x',
  'xpos',
  'tall',
  'fgcolor_minmode',
  'color_lodef',
  'labelText',
  '',
];

export async function* cases(count: number): AsyncGenerator<Case> {
  const kept = count === KEPT;
  for (let i = 0; i < count; i++) {
    const d = dice(i * 6151 + 5);
    // First every texture as it is.
    if (!kept && i < VTFS.length) {
      const path = VTFS[i]!;
      yield {
        ask: { vtf: path, frame: 0, put: [], cut: null },
        got: decoded(new Uint8Array(readFileSync(join(PUBLIC, path))), 0),
      };
      continue;
    }
    const kind = i % 13;
    if (kind === 0) {
      const path = d.pick(VTFS);
      const { put, cut, out } = harm(d, new Uint8Array(readFileSync(join(PUBLIC, path))), 100);
      const frame = d.pick([0, 0, 1, 7, 300]);
      yield { ask: { vtf: path, frame, put, cut }, got: decoded(out, frame) };
    } else if (kind === 1 || kind === 2) {
      const bytes = texture(d, kept);
      yield { ask: { bytes: Buffer.from(bytes).toString('hex'), frame: kind }, got: decoded(bytes, kind) };
    } else if (kind === 3) {
      const file = d.next() < 0.5 ? d.pick(VMTS) : null;
      const text = file ? base(file)! : material(d);
      const doc = parseVmt(text);
      const { shader: _, ...info } = doc ? materialInfo(doc) : { shader: '' };
      yield {
        ask: file ? { vmt: file } : { vmtText: text },
        got: doc && {
          shader: doc.shader,
          params: Object.fromEntries(doc.params),
          include: doc.include ?? null,
          info,
          field: distanceFieldOf(doc.params),
        },
      };
    } else if (kind === 4 || kind === 5) yield await picture(d);
    else if (kind === 6) {
      const path = d.pick(FONTS);
      const { put, cut, out } = harm(d, new Uint8Array(readFileSync(join(PUBLIC, path))), 400);
      yield {
        ask: { font: path, put, cut },
        got: { names: readFontNames(out).map((name) => name.toWellFormed()), cell: readFontCell(out) ?? null },
      };
    } else if (kind === 7) yield await fonts(d);
    else if (kind === 8) yield hues(d);
    else if (kind === 9) yield panels(d, i);
    else if (kind === 10) yield changes(d);
    else if (kind === 11) yield excerpt(d);
    else {
      const key = d.next() < 0.5 ? d.pick(KEYS) : (propsKeys(d.pick(PANELS), d) ?? '');
      const from = d.pick([SCHEME, 'resource/sourcescheme.res']);
      yield {
        ask: { key, scheme: from },
        got: {
          values: valueCompletions(key, parseScheme(base(from) ?? '', PC_ENV)),
          color: isColorProp(key),
          suggested: ['image', 'panel', key].map(suggestedColorKey),
        },
      };
    }
  }
}

function propsKeys(file: string, d: Dice): string | undefined {
  const keys: string[] = [];
  kvWalk(parseKv(base(file)!), (node) => void (node.value && keys.push(node.key.text)));
  return keys.length ? d.pick(keys) : undefined;
}
