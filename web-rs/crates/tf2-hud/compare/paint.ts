/** Scenes on a canvas that writes down what is done with it, and what the editor draws over them. */
import { fontCss } from '@/lib/tf2-hud/assets/fonts';
import { DEFAULT_TEST_STATE, FIXTURE_PRESETS, varsFromState } from '@/lib/tf2-hud/fixtures';
import { gateFor, progressFor } from '@/lib/tf2-hud/game-state';
import { PAGES } from '@/lib/tf2-hud/pages';
import { buildScene } from '@/lib/tf2-hud/scene/build';
import {
  drawBorder,
  handlePoints,
  hitHandle,
  lineWidthOf,
  paintOverlay,
  paintScene,
  type OverlayOptions,
} from '@/lib/tf2-hud/scene/paint';
import type { DrawOp, ImageOp, PanelNode, Scene, TextOp } from '@/lib/tf2-hud/scene/types';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { Case } from '../../../../scripts/web-rs/compare';
import { base, dice } from './base';

export const KEPT = 95;
type Dice = ReturnType<typeof dice>;

/** A letter's width in a font: anything, but the same in Rust. */
function wide(font: string, text: string): number {
  let h = 0;
  for (const c of font) h = (h * 31 + c.codePointAt(0)!) % 9973;
  let w = 0;
  for (const c of text) w += ((c.codePointAt(0)! * 7 + h) % 40) / 3;
  return w;
}

interface Bitmap {
  id: string;
  width: number;
  height: number;
}
class Pattern {
  at: unknown;
  constructor(
    readonly image: unknown,
    readonly repeat: string,
  ) {}
  setTransform(matrix: { at: unknown }) {
    this.at = matrix.at;
  }
}
class Sheet {
  readonly pen = pen();
  constructor(
    readonly width: number,
    readonly height: number,
  ) {}
  getContext = () => this.pen.g;
}
const shown = (image: Bitmap | Sheet) =>
  image instanceof Sheet ? { sheet: [image.width, image.height], calls: image.pen.calls } : image.id;

function pen() {
  const calls: unknown[] = [];
  const say = (name: string, ...rest: unknown[]) => void calls.push([name, ...rest]);
  const state = { alpha: 1, font: '' };
  const saved: (typeof state)[] = [];
  const g: Record<string, unknown> = {
    save: () => (saved.push({ ...state }), say('save')),
    restore: () => (Object.assign(state, saved.pop()), say('restore')),
    measureText: (text: string) => ({ width: wide(state.font, text) }),
    createPattern: (image: Bitmap | Sheet, repeat: string) => new Pattern(shown(image), repeat),
    drawImage: (image: Bitmap | Sheet, ...to: number[]) =>
      say('drawImage', shown(image), ...(to.length === 2 ? [...to, image.width, image.height] : to)),
  };
  for (const name of [
    'translate',
    'rotate',
    'transform',
    'beginPath',
    'closePath',
    'moveTo',
    'lineTo',
    'rect',
    'roundRect',
    'arc',
    'clip',
    'fill',
    'stroke',
    'fillRect',
    'strokeRect',
    'setLineDash',
    'fillText',
    'strokeText',
  ])
    g[name] = (...rest: unknown[]) => say(name, ...rest);
  for (const name of [
    'fillStyle',
    'strokeStyle',
    'lineWidth',
    'lineJoin',
    'fontKerning',
    'textAlign',
    'textBaseline',
    'globalCompositeOperation',
    'imageSmoothingEnabled',
  ])
    Object.defineProperty(g, name, {
      set(v: unknown) {
        say(name, v instanceof Pattern ? { ...v } : v);
      },
    });
  Object.defineProperty(g, 'globalAlpha', {
    get: () => state.alpha,
    set(v: number) {
      state.alpha = v;
      say('globalAlpha', v);
    },
  });
  Object.defineProperty(g, 'font', {
    get: () => state.font,
    set(v: string) {
      state.font = v;
      say('font', v);
    },
  });
  return { g: g as unknown as CanvasRenderingContext2D, calls };
}
Object.assign(globalThis, {
  OffscreenCanvas: Sheet,
  DOMMatrix: class {
    at = [0, 0, 1, 1];
    translate(x: number, y: number) {
      this.at = [x, y, 1, 1];
      return this;
    }
    scale(x: number, y = x) {
      this.at = [this.at[0]!, this.at[1]!, x, y];
      return this;
    }
  },
});

const scheme = parseScheme(base('resource/clientscheme.res')!, PC_ENV);
const texts = new Map<string, string | undefined>();
const readText = (path: string) => {
  if (!texts.has(path)) texts.set(path, base(path));
  return texts.get(path);
};
const scenes = new Map<string, Scene>();
/** A page of the game's own HUD as the editor would build it. */
function scene(d: Dice): Scene {
  const page = d.pick(PAGES);
  const preset = d.upTo(FIXTURE_PRESETS.length + 1);
  const height = d.pick([480, 720, 1080]);
  const key = `${page.id} ${preset} ${height}`;
  let had = scenes.get(key);
  if (!had) {
    if (scenes.size > 200) scenes.clear();
    const test = { ...DEFAULT_TEST_STATE, ...page.state, ...FIXTURE_PRESETS[preset]?.patch };
    had = buildScene(
      {
        readText,
        scheme,
        env: PC_ENV,
        screen: { w: Math.round((height * 16) / 9), h: height },
        minmode: false,
        showHidden: preset % 3 === 0,
        forceShown: new Set(),
        forceHidden: new Set(),
        vars: varsFromState(test),
        strings: new Map(),
        progress: test.progress / 100,
        gate: gateFor(test),
        progressFor: progressFor(test),
        player: { playerClass: test.playerClass, team: test.team },
      },
      page.files,
    );
    scenes.set(key, had);
  }
  return had;
}

const WORDS = [
  'Health 125',
  '',
  ' ',
  'a',
  'one two three  four five',
  ' lead and trail ',
  'WWWWWWWWWWWWWWWWWWWWWWWWWWWW',
  'a\nb c\n\nd',
  'a\\nb',
  'e\u0301te\u0301 long words here',
  'مرحبا بكم في اللعبة ',
  '👨‍👩‍👧 family of 3',
  'naïve café ©',
  'ไทย ภาษา',
  'tab\tand\u00a0nbsp',
  '日本語のテキストです',
  '\u{1f600}x',
  '𝒳𝒴 math',
  '.....',
];
const FACES = ['TF2 Build', 'TF2', 'Verdana', 'Lucida Console', 'Nope "x"', 'TF2 Secondary'];
const half = (d: Dice, n: number) => d.upTo(n * 2) / 2;

function face(d: Dice) {
  return {
    fontName: d.pick(FACES),
    px: d.pick([8, 12, 13.5, 20, 31, 62.5, 0.505]),
    weight: d.pick([0, 400, 500, 700]),
    italic: d.next() < 0.2,
    underline: d.next() < 0.2,
    outline: d.next() < 0.3,
    dropshadow: d.next() < 0.3,
  };
}
const color = (d: Dice) => ({ r: d.upTo(256), g: d.upTo(256), b: d.upTo(256), a: d.pick([0, 255, 128, d.upTo(256)]) });
const area = (d: Dice) => ({
  x: half(d, 900),
  y: half(d, 500),
  w: d.next() < 0.1 ? 0 : half(d, 400),
  h: d.next() < 0.1 ? 0 : half(d, 120),
});

function text(d: Dice, op?: TextOp): TextOp {
  return {
    t: 'text',
    rect: op?.rect ?? area(d),
    text: d.pick(WORDS),
    color: color(d),
    ...face(d),
    align: d.pick(['left', 'center', 'right'] as const),
    valign: d.pick(['top', 'middle', 'bottom'] as const),
    wrap: d.next() < 0.5,
    centerWrap: d.next() < 0.3 ? true : undefined,
    insetX: d.pick([0, 0, 6, -3]),
    insetY: d.pick([0, 0, 4]),
    fit: d.next() < 0.3 ? Array.from({ length: d.upTo(4) }, () => face(d)) : undefined,
  };
}

function image(d: Dice, op?: ImageOp): ImageOp {
  const out: ImageOp = { t: 'image', rect: op?.rect ?? area(d), path: op?.path ?? d.pick(['a', 'b', 'c', 'd']) };
  if (d.next() < 0.4) out.tint = color(d);
  if (d.next() < 0.3) out.clipX = d.pick([0, 0.25, 0.7, 1.5, -1]);
  if (d.next() < 0.3) out.clipY = d.pick([0, 0.25, 0.7, 1.5, -1]);
  if (d.next() < 0.2) out.pie = d.pick([0, 0.3, 1, -0.5]);
  const { x, y, w, h } = out.rect;
  const how = d.upTo(9);
  if (how === 0) out.native = true;
  if (how === 1) out.tile = d.pick(['both', 'x', 'y'] as const);
  if (how === 2) out.nine = { src: [d.upTo(40), d.upTo(40)], draw: [d.upTo(60), d.upTo(60)] };
  if (how === 3) out.rotate = d.pick([1, 2, 3] as const);
  if (how === 4) out.angle = d.pick([0, 30, -77.5]);
  if (how === 5)
    out.tail = [
      { x: x + w, y },
      { x, y: y + h },
      { x, y },
    ];
  if (how === 6) out.item = true;
  return out;
}

/** An op that no page of the game's has, or one of its own changed. */
function made(d: Dice, op?: DrawOp): DrawOp {
  const kind = op?.t ?? d.pick(['text', 'text', 'image', 'image', 'rect', 'dynamic', 'outline', 'border'] as const);
  const rect = op?.rect ?? area(d);
  if (kind === 'text') return text(d, op as TextOp);
  if (kind === 'image') return image(d, op as ImageOp);
  if (kind === 'rect') return { t: 'rect', rect, fill: color(d), radius: d.pick([0, 4, 900]) };
  if (kind === 'dynamic') return { t: 'dynamic', rect, label: d.pick(WORDS) };
  if (kind === 'outline') return { t: 'outline', rect, color: color(d), dashed: d.next() < 0.5 };
  const side = () =>
    Array.from({ length: d.upTo(3) }, () => ({ color: '', offset: [d.upTo(3), d.upTo(3)] as [number, number] }));
  const border = {
    inset: [0, 0, 0, 0] as [number, number, number, number],
    backgroundType: 0,
    left: side(),
    right: side(),
    top: side(),
    bottom: side(),
  };
  const colors = (n: number) => Array.from({ length: Math.max(0, n - d.upTo(2)) }, () => color(d));
  return {
    t: 'border',
    rect,
    border,
    colors: {
      left: colors(border.left.length),
      right: colors(border.right.length),
      top: colors(border.top.length),
      bottom: colors(border.bottom.length),
    },
    scale: 1,
  };
}

/** Only what paints it: questions are kept. */
function small(node: PanelNode) {
  const { id, rect, shown, alpha, clip, ops } = node;
  const brief = (op: DrawOp): object => {
    if (op.t === 'dynamic') return { t: op.t, rect: op.rect, label: op.label };
    if (op.t !== 'border') return op;
    const { left, right, top, bottom } = op.border;
    const offsets = Object.fromEntries(
      Object.entries({ left, right, top, bottom }).map(([side, all]) => [side, all.map((layer) => layer.offset)]),
    );
    return { t: op.t, rect: op.rect, offsets, colors: op.colors };
  };
  return { id, rect, shown, alpha, clip, ops: ops.map(brief) };
}

export function* cases(count: number): Generator<Case> {
  const few = count === KEPT;
  for (let i = 0; i < count; i++) {
    const d = dice(i * 4409 + 71);
    const all = scene(d).nodes;
    const own = i % 2 === 1;
    const from = d.upTo(all.length);
    let nodes: PanelNode[] = all
      .slice(from, from + (few ? 1 : i % 10 ? 8 : 400))
      .map((node) => ({ ...node, shown: node.shown || d.next() < 0.3 }));
    if (own) {
      nodes = nodes.slice(0, 2).map((node) => ({
        ...node,
        shown: true,
        alpha: d.next() < 0.3 ? d.pick([0, 0.5, 1]) : undefined,
        clip: d.next() < 0.3 ? area(d) : undefined,
        ops: [
          ...node.ops.map((op) => (d.next() < 0.7 ? made(d, op) : op)),
          ...Array.from({ length: d.upTo(few ? 3 : 6) }, () => made(d)),
        ].slice(0, few ? 3 : 99),
      }));
    }
    const images: Record<string, unknown> = {};
    for (const op of nodes.flatMap((node) => node.ops)) {
      if (op.t !== 'image' || op.path in images) continue;
      const [width, height] = [d.pick([1, 16, 64, 256]), d.pick([1, 32, 64, 128])];
      const finer = d.pick([1, 1, 2]);
      const bitmap = { id: op.path, width: width * finer, height: height * finer };
      images[op.path] =
        d.next() < 0.15
          ? null
          : d.next() < 0.1
            ? 'loading'
            : { bitmap, width, height, additive: d.next() < 0.3, alpha: d.pick([1, 1, 0.5]) };
    }
    const options = { showBounds: d.next() < 0.3, hideMissing: d.next() < 0.3, skipDynamic: d.next() < 0.3 };
    const painted = pen();
    const g = painted.g;
    paintScene(g, { screen: { w: 0, h: 0 }, nodes, images: [] }, {
      ...options,
      skipDynamic: options.skipDynamic ? (node) => node.name.length % 2 === 0 : undefined,
      images: { get: (path: string) => (images[path] === 'loading' ? undefined : images[path]) },
    } as unknown as Parameters<typeof paintScene>[2]);
    const at = () => (d.next() < 0.5 && nodes.length ? d.upTo(nodes.length) : undefined);
    const several = () => (d.next() < 0.5 ? [] : nodes.map((_, n) => n).filter(() => d.next() < 0.5));
    const over = {
      guide: at(),
      axis: d.pick(['xpos', 'ypos', 'wide', 'tall'] as const),
      align: d.pick(['start', 'center', 'end'] as const),
      parent: area(d),
      selected: at(),
      hover: at(),
      also: several(),
      block: several(),
      marquee: d.next() < 0.3 ? area(d) : undefined,
      px: d.pick([1, 0.5, 1.7]),
    };
    const node = (n: number | undefined) => (n === undefined ? undefined : nodes[n]);
    const overlay = pen();
    paintOverlay(overlay.g, {
      guide:
        over.guide === undefined
          ? undefined
          : { node: nodes[over.guide], parent: over.parent, key: over.axis, align: over.align },
      selected: node(over.selected),
      hover: node(over.hover),
      alsoSelected: over.also.map((n) => nodes[n]),
      blockMembers: over.block.map((n) => nodes[n]),
      marquee: over.marquee,
      pxPerCss: over.px,
    } as OverlayOptions);
    const [hx, hy] = [
      over.parent.x + d.pick([0, 3, over.parent.w / 2, over.parent.w]),
      over.parent.y + d.pick([0, 9, over.parent.h / 2, over.parent.h]),
    ];
    const swatch = pen();
    const border = nodes.flatMap((n) => n.ops).find((op) => op.t === 'border');
    if (border?.t === 'border') drawBorder(swatch.g, border);
    const { fontName, px } = face(d);
    const line = d.pick(WORDS);
    const skips = options.skipDynamic ? nodes.map((n) => n.name.length % 2 === 0) : null;
    yield {
      ask: {
        nodes: nodes.map(small),
        images,
        options: { ...options, skips },
        over,
        hit: [hx, hy],
        line,
        font: [fontName, px],
      },
      got: {
        scene: painted.calls,
        overlay: overlay.calls,
        hit: hitHandle(over.parent, hx, hy, over.px) ?? null,
        handles: Object.entries(handlePoints(over.parent)).map(([id, [x, y]]) => [id, x, y]),
        swatch: swatch.calls,
        guess: lineWidthOf(line, { fontName, px, weight: 0 }),
        css: fontCss(fontName, px, 0, false),
      },
    };
  }
}
