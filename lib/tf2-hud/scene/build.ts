/**
 * Panel files → `Scene`.
 *
 * Each `.res` file loaded by a HUD element or dialog describes a *frame* (its
 * first block, positioned on the screen) and *children* (every other block,
 * positioned relative to the frame). That matches how `LoadControlSettings`
 * treats them closely enough for layout to agree with the game at any
 * resolution — which is the property the editor's preview depends on.
 */

import { armedProps, SCHEME_ARMED } from '../play/style';
import { parseKv } from '../kv/parse';
import { activeEntries, mergeProps, propsFromMap, propsOf, type Props } from '../kv/props';
import { kvRange } from '../kv/query';
import type { KvDoc, KvNode } from '../kv/types';
import { layoutRect, pinOf, screenScale, translate, type Rect, type Screen } from '../layout/geometry';
import { ALPHA_KEY } from '../anim/style';
import { placeholderFor } from '../placeholders';
import { ownValue } from '../util/own-value';
import type { CondEnv } from '../scheme/cond';
import { borderOf, pickFont, resolveColor, type Rgba, type Scheme } from '../scheme/scheme';
import { MODEL_PANEL, modelSpecOf } from './model-spec';
import { lineWidthOf } from './paint';
import type { DrawOp, FitFont, HAlign, ImageOp, PanelNode, Scene, TextOp, VAlign } from './types';

export interface SceneContext {
  /** Text of a project file, or `undefined` when it does not exist. */
  readText(path: string): string | undefined;
  scheme: Scheme;
  env: CondEnv;
  screen: Screen;
  minmode: boolean;
  /** Reveal panels whose own `visible` is 0. */
  showHidden: boolean;
  forceShown: ReadonlySet<string>;
  forceHidden: ReadonlySet<string>;
  /** `%name%` substitutions (lower-case keys). */
  vars: ReadonlyMap<string, string>;
  /** `#Token` localisation (keys lower-case, without the `#`). */
  strings: ReadonlyMap<string, string>;
  /** Fill fraction for progress bars, 0–1. */
  progress: number;
  /** Forces a panel on (`true`) or off (`false`) for the current class/weapon/situation; `undefined` = its own `visible`. */
  gate?: (file: string, name: string) => boolean | undefined;
  /** Fill (0–1) for a specific progress bar, or `undefined` for `progress`. */
  progressFor?: (file: string, name: string) => number | undefined;
  /** Who is playing, for team-coloured backgrounds and class images. */
  player?: {
    playerClass: string;
    team: 'red' | 'blue';
  };
  /**
   * Adjust a panel's properties just before it is laid out and drawn: Play mode's hover colours and
   * running HUD animations use it. `name` is the entry's key; return `props` itself for no change.
   */
  styleFor?: (file: string, name: string, props: Props) => Props;
  /**
   * What the game sets on a panel at run time, by its key path in its file: a label's text (a clock, a
   * player's name — `labeltext`), an image the code picks (`image`), a vertical fill (`FILL_KEY`).
   * Merged over the panel's own keys. The in-game HUD uses it; the editor's preview does not.
   */
  overridesFor?: (file: string, keyPath: readonly string[]) => Readonly<Record<string, string>> | undefined;
  /**
   * Conditional blocks that apply (lower-case, `if_expected`): the game passes these names when it loads a
   * file, and the keys inside a matching block win over the panel's own (`LoadControlSettings` conditions).
   */
  conditions?: ReadonlySet<string>;
  /**
   * Panels the game's code fills with other panel files at run time beyond the fixed ones
   * (`embeddedFileFor`): a list's rows, a dialog's content, the MvM wave's enemy counters.
   */
  embeds?: (file: string, name: string) => readonly SceneEmbed[] | undefined;
  /** The one panel (by node id) drawn in its armed look: a file loaded several times has several of each. */
  armedId?: string | null;
}

/** A panel file loaded into a panel by the game's code (`SceneContext.embeds`). */
export interface SceneEmbed {
  file: string;
  /** Where it sits in the panel, in virtual units; absent: it fills the panel. */
  at?: { x: number; y: number; w: number; h: number };
  /** `%variables%` of this copy (lower-case keys), over the scene's. */
  vars?: Readonly<Record<string, string>>;
  /** Keys the code sets on this copy's panels, by lower-case panel name. */
  panels?: Readonly<Record<string, Readonly<Record<string, string>>>>;
}

/**
 * A scene-only key (never in a file): the fraction (0–1) of an image panel shown, filled from the bottom —
 * how the game draws a health cross (`CTFHealthPanel`) or a building's health bar.
 */
export const FILL_KEY = '_rmh_fill_y';
/** Scene-only keys like it: a compass's heading in degrees, and how much of the timer's ring is left (0–1). */
export const ANGLE_KEY = '_rmh_angle';
export const RING_KEY = '_rmh_ring';
/** Scene-only: what the game's code has put in a text box or shows as a drop-down's choice. */
export const TEXT_KEY = '_rmh_text';

/* ───────────────────────── parse cache ───────────────────────── */

const PARSE_CACHE_MAX = 96;
const parseCache = new Map<string, KvDoc>();

export function parseCached(text: string): KvDoc {
  const hit = parseCache.get(text);
  if (hit) {
    parseCache.delete(text);
    parseCache.set(text, hit);
    return hit;
  }
  const doc = parseKv(text);
  parseCache.set(text, doc);
  if (parseCache.size > PARSE_CACHE_MAX) {
    const oldest = parseCache.keys().next().value;
    if (oldest !== undefined) parseCache.delete(oldest);
  }
  return doc;
}

/* ───────────────────────── #base ───────────────────────── */

/** `path` relative to the folder of `from`, as KeyValues resolves a `#base` line. */
function relativeFile(from: string, path: string): string {
  const out = from.split('/').slice(0, -1);
  for (const p of path.replace(/\\/g, '/').toLowerCase().split('/')) {
    if (p === '..') out.pop();
    else if (p && p !== '.') out.push(p);
  }
  return out.join('/');
}

/** The files `text` (at `file`) merges in with `#base` / `#include`, in order. */
export function baseFilesOf(file: string, text: string): string[] {
  if (!/#(?:base|include)/i.test(text)) return [];
  return parseCached(text)
    .roots.filter((n) => n.value && /^#(?:base|include)$/i.test(n.key.text))
    .map((n) => relativeFile(file, n.value!.text));
}

/** Every file `files` bring in through `#base`, however deep, as far as the texts are loaded. */
export function baseClosure(files: readonly string[], readText: (path: string) => string | undefined): string[] {
  const own = new Set(files);
  const seen = new Set<string>();
  const todo = [...files];
  for (let f = todo.pop(); f !== undefined; f = todo.pop()) {
    const text = readText(f);
    if (text === undefined) continue;
    for (const b of baseFilesOf(f, text)) {
      if (seen.has(b)) continue;
      seen.add(b);
      todo.push(b);
    }
  }
  return [...seen].filter((f) => !own.has(f));
}

/** A panel file as the game sees it: its own block, with what its `#base` files add under it. */
interface PanelDoc {
  top: KvNode;
  /** Where a block that came from a `#base` file is written. */
  from: ReadonlyMap<KvNode, { file: string; path: string[] }>;
}

const NO_ORIGINS: PanelDoc['from'] = new Map();
const BASE_DEPTH_MAX = 6;

/**
 * Reads a panel file and merges its `#base` files under it (`KeyValues::RecursiveMergeKeyValues`: the
 * file's own keys win; blocks both have are merged; the rest is appended). A file without `#base` is
 * returned as parsed.
 */
function panelDoc(readText: (path: string) => string | undefined, file: string, depth = 0): PanelDoc | undefined {
  const text = readText(file);
  if (text === undefined) return undefined;
  const doc = parseCached(text);
  const own = doc.roots.find((n) => n.children) ?? doc.roots[0];
  const bases = depth < BASE_DEPTH_MAX ? baseFilesOf(file, text).filter((b) => b !== file) : [];
  if (!bases.length) return own ? { top: own, from: NO_ORIGINS } : undefined;
  const from = new Map<KvNode, { file: string; path: string[] }>();
  let top: KvNode | undefined = own?.children ? own : undefined;
  for (const b of bases) {
    const base = panelDoc(readText, b, depth + 1);
    if (!base?.top.children) continue;
    const adopt = (n: KvNode, path: string[]) => {
      const at = base.from.get(n) ?? { file: b, path };
      from.set(n, at);
      for (const c of n.children ?? []) adopt(c, [...at.path, c.key.text]);
    };
    if (!top) {
      top = base.top;
      for (const c of base.top.children) adopt(c, [base.top.key.text, c.key.text]);
      continue;
    }
    const merge = (mine: KvNode, theirs: KvNode, path: string[]): KvNode => {
      const children = [...(mine.children ?? [])];
      for (const t of theirs.children ?? []) {
        const key = t.key.text.toLowerCase();
        const i = children.findIndex((c) => c.key.text.toLowerCase() === key && c.cond?.text === t.cond?.text);
        const p = [...path, t.key.text];
        if (i < 0) {
          children.push(t);
          adopt(t, p);
        } else if (children[i].children && t.children) children[i] = merge(children[i], t, p);
      }
      const merged = { ...mine, children };
      const at = from.get(mine);
      if (at) from.set(merged, at);
      return merged;
    };
    top = merge(top, base.top, [base.top.key.text]);
  }
  return top ? { top, from } : undefined;
}

/* ───────────────────────── control kinds ───────────────────────── */

type Kind = 'label' | 'image' | 'button' | 'progress' | 'check' | 'radio' | 'input' | 'dynamic' | 'panel';

const DYNAMIC =
  /^(cavatarimagepanel|cmodelpanel|citemmodelpanel|cembeddeditemmodelpanel|cbasemodelpanel|cmodelimagepanel|ctfplayermodelpanel|cstorepreview\w*|html|sectionedlistpanel|cexrichtext|richtext|cquest\w*|cnavigationpanel|cctfstaticbadgepanel|ctfstaticbadgepanel|scrollbar|menu|listpanel)$/i;

export function kindOf(control: string): Kind {
  const c = control.toLowerCase();
  if (DYNAMIC.test(c)) return 'dynamic';
  if (c === 'checkbutton') return 'check';
  if (c === 'radiobutton') return 'radio';
  if (c === 'textentry' || c === 'combobox') return 'input';
  if (c.includes('progressbar')) return 'progress';
  if (c.includes('button')) return 'button';
  if (c.endsWith('label') || c === 'label') return 'label';
  if (
    c === 'imagepanel' ||
    c === 'ctfimagepanel' ||
    c === 'ciconpanel' ||
    c === 'scalableimagepanel' ||
    c === 'ctfarrowpanel' ||
    c === 'ctfclassimage' ||
    c === 'cschinticon'
  )
    return 'image';
  return 'panel';
}

/* ───────────────────────── helpers ───────────────────────── */

/** `Panel::GetCornerTextureSize`: half of 8 virtual units, at least the corner texture's own 8 pixels. */
const cornerRadius = (scale: number) => Math.max(8, Math.trunc(Math.trunc(8 * scale) / 2));

/** Resolve a materials path as `ImagePanel` does: rooted at `materials/vgui/`. */
export function imagePath(raw: string): string {
  const parts = ['materials', 'vgui', ...raw.replace(/\\/g, '/').split('/')];
  const out: string[] = [];
  for (const p of parts) {
    if (p === '..') out.pop();
    else if (p && p !== '.') out.push(p);
  }
  return out.join('/').replace(/\.(vtf|vmt|png|tga|jpg)$/i, '');
}

/** Class names as they appear in `class_<name>red` material files. */
const CLASS_FILE: Record<string, string> = {
  demoman: 'demo',
  engineer: 'engi',
};

/** Properties whose value is user-visible text, so a `#Token` or `%var%` in them is resolved. */
export const TEXT_KEYS: ReadonlySet<string> = new Set([
  'labeltext',
  'text',
  'title',
  'subtitle',
  'header',
  'description',
  'tooltiptext',
  'tooltip',
  'explanation_title',
  'explanation_body',
  'trainingtitle',
  'label',
  'string',
]);

/** `TF_IndividualUberCharges` → `Individual Uber Charges`: a readable stand-in for a localisation token with no string. */
export function humanizeToken(token: string): string {
  return token
    .replace(/^(TF|Hud|HUD|Tf)_/, '')
    .replace(/_+/g, ' ')
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .trim();
}

/** Resolve `#Token` localisation and `%var%` substitution the way a label does. */
export function substituteLabel(
  raw: string,
  vars: ReadonlyMap<string, string>,
  strings: ReadonlyMap<string, string>,
): string {
  let text = raw;
  if (text.startsWith('#')) {
    const key = text.slice(1).toLowerCase();
    text = strings.get(key) ?? humanizeToken(text.slice(1));
  }
  // VGUI hotkey markers: `&3` draws "3" (underlined in game), `&&` a literal ampersand.
  if (text.includes('&')) text = text.replace(/&(&|[^&\s])/g, '$1');
  return text.replace(/%([A-Za-z0-9_]+)%/g, (_m, name: string) => vars.get(name.toLowerCase()) ?? placeholderFor(name));
}

function substitute(ctx: SceneContext, raw: string): string {
  return substituteLabel(raw, ctx.vars, ctx.strings);
}

function parseAlignment(raw: string | undefined): {
  h: HAlign;
  v: VAlign;
} {
  const a = (raw ?? 'west').toLowerCase();
  // A word VGUI does not know (`left`) leaves the label at its default, west (Label::ApplySettings).
  const h: HAlign = a.includes('east') ? 'right' : /^(center|north|south)$/.test(a) ? 'center' : 'left';
  const v: VAlign = a.startsWith('north') ? 'top' : a.startsWith('south') ? 'bottom' : 'middle';
  return {
    h,
    v,
  };
}

function colorProp(ctx: SceneContext, props: Props, ...keys: string[]): Rgba | undefined {
  for (const k of keys) {
    const c = resolveColor(ctx.scheme, props.get(k));
    if (c) return c;
  }
  return undefined;
}

const WHITE: Rgba = {
  r: 255,
  g: 255,
  b: 255,
  a: 255,
};

function fontOf(ctx: SceneContext, name: string | undefined): FitFont {
  const font = pickFont(ctx.scheme, name, ctx.screen.h);
  return {
    fontName: font?.def.name ?? 'Verdana',
    px: font?.px ?? 12 * screenScale(ctx.screen),
    weight: font?.def.weight ?? 400,
    italic: font?.def.italic ?? false,
    underline: font?.def.underline ?? false,
    outline: font?.def.outline ?? false,
    dropshadow: font?.def.dropshadow ?? false,
  };
}

/** A `CAutoFittingLabel`'s fonts: `"0" "Font"` values, or the older blocks with a `font` in each. */
function fitFonts(ctx: SceneContext, label: KvNode): FitFont[] | undefined {
  const list = activeEntries(label, ctx.env).find((e) => e.children && e.key.text.toLowerCase() === 'fonts');
  if (!list) return undefined;
  const entries = activeEntries(list, ctx.env);
  const names = [
    ...entries
      .filter((e) => e.children)
      .map((e) => activeEntries(e, ctx.env).find((c) => c.key.text.toLowerCase() === 'font')?.value?.text),
    ...entries.filter((e) => !e.children).map((e) => e.value?.text),
  ];
  return names.length ? names.map((n) => fontOf(ctx, n)) : undefined;
}

/** `wide` of a button's text inset when its file gives none (`Button::ApplySettings`), in virtual units. */
const BUTTON_INSET = 6;

function textOp(ctx: SceneContext, props: Props, rect: Rect, text: string, color: Rgba, button = false): TextOp {
  const scale = screenScale(ctx.screen);
  const { h, v } = parseAlignment(props.get('textalignment'));
  const proportional = props.bool('use_proportional_insets', false);
  const centerWrap = props.bool('centerwrap', false);
  const insetX = props.has('textinsetx')
    ? Math.trunc(props.num('textinsetx', 0) * (proportional ? scale : 1))
    : button
      ? Math.trunc(BUTTON_INSET * scale)
      : 0;
  const insetY = props.num('textinsety', 0);
  return {
    t: 'text',
    rect,
    text: props.bool('allcaps', false) ? text.toUpperCase() : text,
    color,
    ...fontOf(ctx, props.get('font')),
    align: h,
    valign: v,
    wrap: props.bool('wrap', false) || centerWrap,
    ...(centerWrap ? { centerWrap } : {}),
    insetX,
    insetY: proportional ? Math.ceil(insetY * scale - 1e-6) : Math.trunc(insetY),
  };
}

function opsFor(
  ctx: SceneContext,
  kind: Kind,
  control: string,
  name: string,
  props: Props,
  rect: Rect,
  isFrame: boolean,
  images: Set<string>,
  progress: number,
  entry: KvNode | null,
): DrawOp[] {
  const ops: DrawOp[] = [];
  const scale = screenScale(ctx.screen);
  const border = borderOf(
    ctx.scheme,
    props.get('border_default') ?? props.get('border') ?? (kind === 'button' ? 'ButtonBorder' : undefined),
  );
  // The panel's border says how its background is filled (`Panel::SetBorder`), over the panel's own key.
  const bgType = border ? border.backgroundType : props.num('paintbackgroundtype', 0);
  const radius = bgType === 2 ? cornerRadius(scale) : 0;

  // Background
  const bg =
    kind === 'button'
      ? (colorProp(ctx, props, 'defaultbgcolor_override', 'bgcolor_override') ??
        resolveColor(ctx.scheme, 'Button.BgColor'))
      : colorProp(ctx, props, 'bgcolor_override');
  if (bg && bg.a > 0 && props.bool('paintbackground', true)) {
    ops.push({
      t: 'rect',
      rect,
      fill: bg,
      radius,
    });
  } else if (!bg && (kind === 'panel' || kind === 'input') && props.bool('paintbackground', false)) {
    const fallback = resolveColor(ctx.scheme, 'Panel.BgColor');
    if (fallback && fallback.a > 0)
      ops.push({
        t: 'rect',
        rect,
        fill: fallback,
        radius,
      });
  }

  // Border
  if (!props.bool('paintborder', true)) {
    // Its colours and shape still apply above; the lines do not draw.
  } else if (border?.image) {
    // A scalable-image border (vgui ScalableImageBorder) paints its nine-slice texture over the panel.
    const path = imagePath(border.image.name);
    images.add(path);
    ops.push({
      t: 'image',
      rect,
      path,
      nine: {
        src: border.image.srcCorner,
        draw: [Math.trunc(border.image.drawCorner[0] * scale), Math.trunc(border.image.drawCorner[1] * scale)],
      },
      ...(border.image.color
        ? { tint: resolveColor(ctx.scheme, border.image.color) ?? { r: 0, g: 0, b: 0, a: 0 } }
        : {}),
    });
  } else if (border) {
    const colors = (layers: typeof border.left) =>
      layers.map(
        (l) =>
          resolveColor(ctx.scheme, l.color) ?? {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
          },
      );
    ops.push({
      t: 'border',
      rect,
      border,
      colors: {
        left: colors(border.left),
        right: colors(border.right),
        top: colors(border.top),
        bottom: colors(border.bottom),
      },
      scale,
    });
  }

  const addImage = (raw: string | undefined, extra?: Partial<ImageOp>) => {
    // Some panels reuse `image`-ish keys for colours ("235 140 140 255"); those are not textures.
    if (!raw || /^\s*-?\d+(?:\.\d+)?(?:\s+-?\d+(?:\.\d+)?){2,3}\s*$/.test(raw)) return;
    const path = imagePath(raw);
    images.add(path);
    ops.push({
      t: 'image',
      rect,
      path,
      ...extra,
    });
  };

  switch (kind) {
    case 'image': {
      const fill = colorProp(ctx, props, 'fillcolor');
      if (fill)
        ops.push({
          t: 'rect',
          rect,
          fill,
          radius: 0,
        });
      // CTFImagePanel swaps in `teambg_<n>` (2 = RED, 3 = BLU); CTFClassImage shows the player's class.
      const team = ctx.player?.team;
      const teamImage = team ? props.get(team === 'red' ? 'teambg_2' : 'teambg_3') : undefined;
      const classImage =
        control.toLowerCase() === 'ctfclassimage' && ctx.player
          ? `../hud/class_${CLASS_FILE[ctx.player.playerClass] ?? ctx.player.playerClass}${ctx.player.team === 'red' ? 'red' : 'blue'}`
          : undefined;
      // ScalableImagePanel and CTFImagePanel stretch only the middle when the file sizes the corners.
      const nine: ImageOp['nine'] | undefined =
        props.num('src_corner_height') > 0 && props.num('draw_corner_height') > 0
          ? {
              src: [props.num('src_corner_width'), props.num('src_corner_height')],
              draw: [
                Math.trunc(props.num('draw_corner_width') * scale),
                Math.trunc(props.num('draw_corner_height') * scale),
              ],
            }
          : undefined;
      const scaled = props.bool('scaleimage', false) || control.toLowerCase() === 'scalableimagepanel';
      const tileAll = props.bool('tileimage', false);
      const across = props.bool('tilehorizontally', tileAll);
      const down = props.bool('tilevertically', tileAll);
      const tile = scaled || !(across || down) ? undefined : across && down ? 'both' : across ? 'x' : 'y';
      const turn = props.num('rotation', 0);
      const rotate = turn === 1 || turn === 2 || turn === 3 ? turn : undefined;
      // CTFArrowPanel's picture is the code's: a compass, grey until a flag gives it a team.
      const compass =
        control.toLowerCase() === 'ctfarrowpanel' ? '../hud/objectives_flagpanel_compass_grey' : undefined;
      const angle = props.num(ANGLE_KEY, 0);
      addImage(classImage ?? teamImage ?? props.get('image') ?? props.get('icon') ?? compass, {
        tint: colorProp(ctx, props, 'drawcolor'),
        native: !scaled && !tile && !nine,
        ...(tile && !nine ? { tile } : {}),
        ...(nine ? { nine } : {}),
        ...(rotate ? { rotate } : {}),
        ...(angle ? { angle } : {}),
        ...(props.has(FILL_KEY)
          ? {
              clipY: Math.max(0, Math.min(1, props.num(FILL_KEY, 1))),
            }
          : {}),
      });
      break;
    }
    case 'progress': {
      if (control.toLowerCase() === 'ctfprogressbar') {
        // A ring that empties as the timer runs down, in the warning colour for its last part.
        const left = Math.max(0, Math.min(1, props.has(RING_KEY) ? props.num(RING_KEY, 1) : progress));
        const warn = 1 - left >= props.num('percent_warning', 0.75);
        const ring = '../hud/objectives_timepanel_progressbar';
        addImage(ring, { tint: colorProp(ctx, props, 'color_inactive') });
        addImage(ring, { tint: colorProp(ctx, props, warn ? 'color_warning' : 'color_active'), pie: left });
        break;
      }
      addImage(props.get('bg_image'));
      const frac = Math.max(0, Math.min(1, progress));
      const fg = props.get('fg_image');
      if (fg) {
        const path = imagePath(fg);
        images.add(path);
        ops.push({
          t: 'image',
          rect,
          path,
          clipX: frac,
        });
      } else {
        const fc = colorProp(ctx, props, 'fgcolor', 'fgcolor_override') ?? WHITE;
        ops.push({
          t: 'rect',
          rect: {
            ...rect,
            w: rect.w * frac,
          },
          fill: fc,
          radius: 0,
        });
      }
      break;
    }
    case 'button':
    case 'label': {
      if (kind === 'button') addImage(props.get('image') ?? props.get('image_default'));
      const raw = props.get('labeltext') ?? props.get('text');
      if (raw !== undefined && raw !== '') {
        const color =
          colorProp(ctx, props, 'defaultfgcolor_override', 'fgcolor_override', 'fgcolor') ??
          (kind === 'button' ? resolveColor(ctx.scheme, 'Button.TextColor') : undefined) ??
          resolveColor(ctx.scheme, 'Label.TextColor') ??
          WHITE;
        ops.push(textOp(ctx, props, rect, substitute(ctx, raw), color, kind === 'button'));
      }
      break;
    }
    case 'check':
    case 'radio': {
      const box = Math.min(rect.h, 14 * scale);
      const gap = 4 * scale;
      // The box is the first of the label's two images: both move with its alignment.
      const words = props.get('labeltext') ?? props.get('text');
      const label = words
        ? textOp(
            ctx,
            props,
            rect,
            substitute(ctx, words),
            colorProp(ctx, props, 'fgcolor_override', 'fgcolor') ?? WHITE,
          )
        : undefined;
      const room = rect.w - box - gap - (label ? lineWidthOf(label.text, label) : 0);
      const shift = !label || label.align === 'left' ? 0 : Math.max(0, label.align === 'right' ? room : room / 2);
      const by = rect.y + (rect.h - box) / 2;
      ops.push({
        t: 'outline',
        rect: {
          x: rect.x + shift,
          y: by,
          w: box,
          h: box,
        },
        color: {
          r: 200,
          g: 187,
          b: 161,
          a: 255,
        },
        dashed: false,
      });
      if (label)
        ops.push({
          ...label,
          align: 'left',
          rect: { ...rect, x: rect.x + shift + box + gap, w: rect.w - shift - box - gap },
        });
      break;
    }
    case 'input': {
      const words = props.get(TEXT_KEY);
      if (words !== undefined) {
        // What the game has put in the box: one line, centred down it, 3 pixels in (TextEntry's DRAW_OFFSET_X).
        const color =
          colorProp(ctx, props, 'fgcolor_override', 'fgcolor') ??
          resolveColor(ctx.scheme, 'TextEntry.TextColor') ??
          WHITE;
        const arrow = control.toLowerCase() === 'combobox' ? Math.round(rect.h * 0.8) : 0;
        const line = { valign: 'middle', insetX: 3, insetY: 0 } as const;
        if (words)
          ops.push({ ...textOp(ctx, props, { ...rect, w: rect.w - arrow }, words, color), ...line, align: 'left' });
        if (arrow) {
          // ComboBoxButton's Marlett arrow.
          const at = { ...rect, x: rect.x + rect.w - arrow, w: arrow };
          ops.push({ ...textOp(ctx, props, at, '\u25be', color), ...line, align: 'center', insetX: 0 });
        }
        break;
      }
      ops.push({
        t: 'outline',
        rect,
        color: {
          r: 200,
          g: 187,
          b: 161,
          a: 200,
        },
        dashed: false,
      });
      break;
    }
    case 'dynamic': {
      const model = entry && MODEL_PANEL.test(control) ? modelSpecOf(entry, control, props, ctx) : undefined;
      ops.push({
        t: 'dynamic',
        rect,
        label: control,
        ...(model ? { model } : {}),
      });
      break;
    }
    default:
      break;
  }

  void name;
  void isFrame;
  return ops;
}

/* ───────────────────────── scene ───────────────────────── */

/** Layout-block names whose panel file does not share their name. */
const LAYOUT_FILE_OVERRIDES: Record<string, string> = {
  hudweaponammo: 'hudammoweapons',
  chealthaccountpanel: 'hudhealthaccount',
  cdamageaccountpanel: 'huddamageaccount',
  cmaintargetid: 'targetid',
  currencystatuspanel: 'hudcurrencyaccount',
  hudkothtimestatus: 'hudobjectivekothtimepanel',
  hudobjectivestatus: 'hudobjectiveflagpanel',
  disguisestatus: 'disguisestatuspanel',
  hudflamerocketcharge: 'hudrocketpack',
};

/** The panel file (base name, no extension) a `hudlayout.res` block positions. */
export function layoutFileFor(blockName: string): string {
  const k = blockName.toLowerCase();
  return ownValue(LAYOUT_FILE_OVERRIDES, k) ?? k.replace(/^c(?=hud)/, '');
}

function intersect(a: Rect, b: Rect): Rect {
  const x = Math.max(a.x, b.x);
  const y = Math.max(a.y, b.y);
  return {
    x,
    y,
    w: Math.max(0, Math.min(a.x + a.w, b.x + b.w) - x),
    h: Math.max(0, Math.min(a.y + a.h, b.y + b.h) - y),
  };
}

export const HUD_LAYOUT_FILE = 'scripts/hudlayout.res';

/**
 * Panels whose own code loads another panel file into themselves at run time (the class calls
 * `LoadControlSettings` with its own file): that file's blocks become the panel's children, laid out
 * inside it. TF2's `CTFFreezePanelHealth` (the killer's health on the freeze cam) loads
 * `FreezePanelKillerHealth.res`; `CTFSpectatorGUIHealth` (a spectated or disguise target's health)
 * loads `SpectatorGUIHealth.res` — SDK `CTFHudPlayerHealth::GetResFilename` and its overrides. HUD
 * files often name these panels with a plain control (`EditablePanel`: the game creates the class
 * by the panel's name), so the name is matched as well.
 */
const EMBEDDED_BY_CONTROL: Readonly<Record<string, string>> = {
  ctffreezepanelhealth: 'resource/ui/freezepanelkillerhealth.res',
  ctfspectatorguihealth: 'resource/ui/spectatorguihealth.res',
  // Mann vs. Machine (CTFHudMannVsMachineStatus's own panels).
  cwavestatuspanel: 'resource/ui/wavestatuspanel.res',
  cwavecompletesummarypanel: 'resource/ui/wavecompletesummarypanel.res',
  cmvmbossstatuspanel: 'resource/ui/tankstatuspanel.res',
  cinworldcurrencystatus: 'resource/ui/mvminworldcurrency.res',
  ctfflagstatus: 'resource/ui/flagstatus.res',
};
const EMBEDDED_BY_NAME: Readonly<Record<string, string>> = {
  freezepanelhealth: 'resource/ui/freezepanelkillerhealth.res',
  spectatorguihealth: 'resource/ui/spectatorguihealth.res',
  objectivestatustimepanel: 'resource/ui/hudobjectivetimepanel.res',
};

/** The panel file a panel loads into itself at run time, if any. */
export function embeddedFileFor(control: string | undefined, name: string): string | undefined {
  return (
    (control ? ownValue(EMBEDDED_BY_CONTROL, control.toLowerCase()) : undefined) ??
    ownValue(EMBEDDED_BY_NAME, name.toLowerCase())
  );
}

/**
 * The class of a panel the game's code makes itself, whose block names none (the main menu's `TFCharacterImage`
 * has its `ControlName` commented out): told from the keys only that class reads.
 */
function madeByCode(name: string, props: Props): string {
  if (props.has('labeltext')) return props.has('command') ? 'CExButton' : 'Label';
  if (/^avatar/i.test(name)) return 'CAvatarImagePanel';
  return props.has('scaleimage') || props.has('image') ? 'ImagePanel' : 'Panel';
}

/** The `ControlName` of a block, read without building its props. */
function controlOf(e: KvNode, env: CondEnv): string | undefined {
  for (const c of activeEntries(e, env)) {
    if (!c.children && c.value && c.key.text.toLowerCase() === 'controlname') return c.value.text;
  }
  return undefined;
}

/** The panel files `text` loads into its panels at run time (see `embeddedFileFor`), in file order. */
export function embeddedFilesOf(text: string, env: CondEnv): string[] {
  const top = parseCached(text).roots.find((n) => n.children);
  const out = new Set<string>();
  const walk = (entries: readonly KvNode[], depth: number) => {
    for (const e of entries) {
      if (!e.children) continue;
      const f = embeddedFileFor(controlOf(e, env), e.key.text);
      if (f) out.add(f);
      if (depth < 16) walk(activeEntries(e, env), depth + 1);
    }
  };
  if (top?.children) walk(activeEntries(top, env), 0);
  return [...out];
}

/** One file's panels, and where the file is in the list being drawn. */
interface PaintGroup {
  z: number;
  order: number;
}

const PLAYER_CLASS_FILE = 'resource/ui/hudplayerclass.res';
const PLAYER_HEALTH_FILE = 'resource/ui/hudplayerhealth.res';
const DISGUISE_STATUS_FILE = 'resource/ui/disguisestatuspanel.res';

/**
 * The order files paint in: their frame's `zpos`, then the list's order. The class and health panels are children of
 * `HudPlayerStatus`, so their `zpos` counts only between themselves: `DisguiseStatus`, an element made after it, is
 * over both.
 */
export function paintOrder(
  files: readonly string[],
  groups: readonly PaintGroup[],
): (a: PaintGroup, b: PaintGroup) => number {
  const player = groups.filter((g) => files[g.order] === PLAYER_CLASS_FILE || files[g.order] === PLAYER_HEALTH_FILE);
  const zOf = (g: PaintGroup) =>
    g.z >= 0 && files[g.order] === DISGUISE_STATUS_FILE ? Math.max(g.z, ...player.map((p) => p.z + 0.5)) : g.z;
  return (a, b) => zOf(a) - zOf(b) || a.order - b.order;
}

export function buildScene(ctx: SceneContext, files: readonly string[]): Scene {
  const scale = screenScale(ctx.screen);
  const screenRect: Rect = {
    x: 0,
    y: 0,
    w: ctx.screen.w,
    h: ctx.screen.h,
  };
  const images = new Set<string>();
  const opts = {
    env: ctx.env,
    minmode: ctx.minmode,
  };
  let styleFile = '';
  const propsFor = (e: KvNode, inFile = styleFile): Props => {
    let base = propsOf(e, opts);
    if (ctx.conditions?.size) {
      for (const c of activeEntries(e, ctx.env)) {
        if (c.children && ctx.conditions.has(c.key.text.toLowerCase())) base = mergeProps(base, propsOf(c, opts));
      }
    }
    return ctx.styleFor ? ctx.styleFor(inFile, e.key.text, base) : base;
  };
  /**
   * The child panels written inside a block: nested blocks that name a control, or a field the panel's code
   * makes itself (`fieldName` alone). Others (`if_vr`, a label's `fonts`, …) are conditionals and lists.
   */
  const childBlocks = (e: KvNode, inFile: string): KvNode[] =>
    activeEntries(e, ctx.env).filter((c) => {
      if (!c.children) return false;
      const p = propsFor(c, inFile);
      return p.has('controlname') || (p.has('fieldname') && p.has('wide'));
    });
  // A file that another file on this page loads into one of its panels is drawn there, not on its own.
  const embeddedHere = new Set<string>();
  for (const f of files) {
    const text = ctx.readText(f);
    if (text !== undefined) for (const e of embeddedFilesOf(text, ctx.env)) if (e !== f) embeddedHere.add(e);
  }

  // `scripts/hudlayout.res` re-states where each HUD element sits. Its block for
  // an element wins over whatever the element's own file says, and it is also
  // what a drag in the preview edits.
  const layoutByName = new Map<string, KvNode>();
  const layoutByFile = new Map<string, KvNode>();
  let layoutRootKey = 'Resource/HudLayout.res';
  const layoutText = ctx.readText(HUD_LAYOUT_FILE);
  if (layoutText !== undefined) {
    const layoutRoot = parseCached(layoutText).roots.find((n) => n.children);
    if (layoutRoot) {
      layoutRootKey = layoutRoot.key.text;
      for (const b of activeEntries(layoutRoot, ctx.env)) {
        if (!b.children) continue;
        const name = b.key.text.toLowerCase();
        if (!layoutByName.has(name)) layoutByName.set(name, b);
        const fileBase = layoutFileFor(b.key.text);
        if (!layoutByFile.has(fileBase)) layoutByFile.set(fileBase, b);
      }
    }
  }
  const groups: {
    z: number;
    order: number;
    nodes: PanelNode[];
  }[] = [];

  files.forEach((file, order) => {
    if (embeddedHere.has(file)) return;
    styleFile = file;
    const read = panelDoc(ctx.readText, file);
    if (!read?.top.children) return;
    const top = read.top;
    /** Blocks that `#base` files added, with the file each is written in. */
    const origins = new Map(read.from);
    const entries = activeEntries(top, ctx.env).filter((e) => e.children);
    if (entries.length === 0) return;

    const first = entries[0];
    const fileBase = file
      .slice(file.lastIndexOf('/') + 1)
      .replace(/\.res$/i, '')
      .toLowerCase();
    const layoutBlock = layoutByFile.get(fileBase) ?? layoutByName.get(first.key.text.toLowerCase());
    const layoutProps = layoutBlock ? propsFor(layoutBlock) : undefined;
    const firstIsElement =
      layoutBlock !== undefined && first.key.text.toLowerCase() === layoutBlock.key.text.toLowerCase();

    // Work out what the frame is: the file's first block, the layout block on its
    // own, or (for a file with neither) the whole screen.
    let frameProps: Props | undefined;
    let frameEntry: KvNode | null = null;
    if (layoutBlock && layoutProps && firstIsElement) {
      frameProps = mergeProps(propsFor(first), layoutProps);
      frameEntry = first;
    } else if (layoutBlock && layoutProps && layoutProps.has('wide') && layoutProps.has('tall')) {
      frameProps = layoutProps;
    } else {
      const own = propsFor(first);
      if (own.has('wide') && own.has('tall')) {
        frameProps = own;
        frameEntry = first;
      }
    }
    // What the game sets on the frame itself (a side panel slid into place).
    const onFrame =
      frameProps && ctx.overridesFor?.(file, [top.key.text, (frameEntry ?? layoutBlock ?? first).key.text]);
    if (frameProps && onFrame) frameProps = mergeProps(frameProps, propsFromMap(onFrame));
    const hasFrame = frameProps !== undefined;
    const frameLocal = frameProps
      ? layoutRect({
          props: frameProps,
          parent: screenRect,
          scale,
        })
      : screenRect;
    const frameName = (frameEntry ?? layoutBlock ?? first).key.text;
    // Panels written inside the frame's own block are its children too (EditablePanel::ApplySettings).
    const inFrame = frameEntry ? childBlocks(frameEntry, file) : [];
    for (const c of inFrame) {
      const at = origins.get(frameEntry!);
      origins.set(c, { file: at?.file ?? file, path: [...(at?.path ?? [top.key.text, frameName]), c.key.text] });
    }
    const children = frameEntry ? [...inFrame, ...entries.slice(1)] : entries;
    // Edits to the frame go to hudlayout.res when it has a block for this element.
    const frameFile = layoutBlock ? HUD_LAYOUT_FILE : file;
    const frameKeyPath = layoutBlock ? [layoutRootKey, layoutBlock.key.text] : [top.key.text, frameName];
    const frameSource = kvRange(layoutBlock ?? frameEntry ?? first);

    const seen = new Map<string, number>();
    /** How deep panel files loaded into panels nest (a file that loads itself stops). */
    let depth = 0;
    const frameId = hasFrame ? `${file}#${frameName}` : null;
    const originX = hasFrame ? frameLocal.x : 0;
    const originY = hasFrame ? frameLocal.y : 0;

    /** What a panel needs to know about the panel it sits in. */
    interface Host {
      /** The file the panel's block is in (a panel file loaded into another panel is its own file). */
      file: string;
      id: string | null;
      shown: boolean;
      keyPath: string[];
      /** Ancestors' bounds the panel is clipped to (VGUI clips children to their parent). */
      clip?: Rect;
      /** The product of the ancestors' alpha (0–1): a faded panel fades what is inside it. */
      alpha: number;
      /** The file loaded into the panel by the game's code, when this is one (`SceneContext.embeds`). */
      embed?: SceneEmbed;
      /** What an image button gives its `SubImage` panel (`CExImageButton`): its colour and picture. */
      subImage?: Readonly<Record<string, string>>;
      /** The scene's variables with the embed's own over them. */
      vars?: ReadonlyMap<string, string>;
    }
    /** What the game sets on a panel at run time, with its own keys under it. */
    const withRuntime = (own: Props, host: Host, keyPath: readonly string[]): Props => {
      const injected = ctx.overridesFor?.(host.file, keyPath);
      const set = ownValue(host.embed?.panels ?? {}, keyPath[keyPath.length - 1]?.toLowerCase() ?? '');
      const sub =
        host.subImage && keyPath[keyPath.length - 1]?.toLowerCase() === 'subimage' ? host.subImage : undefined;
      let props = sub ? mergeProps(own, propsFromMap(sub)) : own;
      if (injected !== undefined) props = mergeProps(props, propsFromMap(injected));
      if (set) props = mergeProps(props, propsFromMap(set));
      return props;
    };
    interface Placed {
      node: PanelNode;
      order: number;
      kids: Placed[];
    }

    const make = (e: KvNode | null, ownProps: Props, rect: Rect, isFrame: boolean, host: Host): PanelNode => {
      const name = e ? e.key.text : frameName;
      const inFile = host.file;
      const origin = e ? origins.get(e) : undefined;
      const keyPath = isFrame ? frameKeyPath : (origin?.path ?? [...host.keyPath, name]);
      const settled = isFrame ? ownProps : withRuntime(ownProps, host, keyPath);
      const control = settled.get('controlname') ?? (e ? madeByCode(name, settled) : 'HudElement');
      const baseId = `${inFile}#${name}`;
      const dup = seen.get(baseId) ?? 0;
      seen.set(baseId, dup + 1);
      const id = dup ? `${baseId}~${dup}` : baseId;
      const props = ctx.armedId === id && kindOf(control) === 'button' ? armedProps(settled, SCHEME_ARMED) : settled;
      const visible = props.bool('visible', true);
      let shown = visible || ctx.showHidden;
      // The game decides what is on screen for this class/weapon (unless the author asked to see everything).
      const gated = ctx.gate?.(inFile, name);
      if (gated !== undefined && !ctx.showHidden) shown = gated;
      if (ctx.forceShown.has(id)) shown = true;
      if (ctx.forceHidden.has(id)) shown = false;
      // A hidden panel hides everything inside it.
      if (!isFrame && !host.shown && (hasFrame || host.id !== null)) shown = false;
      // A panel's own `alpha` (0–255), or the one an animation is giving it, fades it and what is inside it.
      const ownAlpha = props.has(ALPHA_KEY) ? props.num(ALPHA_KEY) : props.num('alpha', 255);
      const alpha = host.alpha * Math.max(0, Math.min(1, ownAlpha / 255));
      const kind = kindOf(control);
      const progress = ctx.progressFor?.(inFile, name) ?? ctx.progress;
      const local = host.vars ? { ...ctx, vars: host.vars } : ctx;
      const ops = shown ? opsFor(local, kind, control, name, props, rect, isFrame, images, progress, e) : [];
      const command = shown ? props.get('command') : undefined;
      return {
        id,
        file: isFrame ? frameFile : (origin?.file ?? inFile),
        keyPath,
        name: props.get('fieldname') ?? name,
        control,
        rect,
        z: props.num('zpos', 0),
        visible,
        shown,
        isFrame,
        alpha: alpha < 1 ? alpha : undefined,
        parentId: isFrame ? null : host.id,
        clip: isFrame ? undefined : host.clip,
        source: isFrame ? frameSource : kvRange(e!),
        ...(command ? { command: substitute(local, command) } : {}),
        ops,
      };
    };

    /** Lay out `siblings` inside a parent of `parentSize` whose top-left is `origin`. */
    const place = (
      siblings: KvNode[],
      origin: {
        x: number;
        y: number;
      },
      parentSize: Rect,
      host: Host,
    ): Placed[] => {
      const byName = new Map<string, KvNode>();
      for (const e of siblings) {
        const k = e.key.text.toLowerCase();
        if (!byName.has(k)) byName.set(k, e);
      }
      const memo = new Map<KvNode, Rect>();
      const resolving = new Set<KvNode>();
      const localRect = (e: KvNode): Rect => {
        const cached = memo.get(e);
        if (cached) return cached;
        // What the game sets at run time can move or size a panel too (the main menu's `if_wider` size).
        const props = withRuntime(propsFor(e, host.file), host, [...host.keyPath, e.key.text]);
        let sibling: Rect | undefined;
        const pin = pinOf(props);
        if (pin && !resolving.has(e)) {
          const target = byName.get(pin.sibling.toLowerCase());
          if (target && target !== e) {
            resolving.add(e);
            sibling = localRect(target);
            resolving.delete(e);
          }
        }
        const r = layoutRect({
          props,
          parent: parentSize,
          scale,
          sibling,
        });
        memo.set(e, r);
        return r;
      };

      return siblings.map((e, order) => {
        const local = localRect(e);
        const abs = translate(local, origin.x, origin.y);
        const ownProps = propsFor(e, host.file);
        const node = make(e, ownProps, abs, false, host);
        if (node.control.toLowerCase() === 'cautofittinglabel' && node.ops.some((o) => o.t === 'text')) {
          const fit = fitFonts(ctx, e);
          if (fit) node.ops = node.ops.map((o) => (o.t === 'text' ? { ...o, fit } : o));
        }
        const nested = childBlocks(e, host.file);
        const inner = {
          x: 0,
          y: 0,
          w: local.w,
          h: local.h,
        };
        const clip = host.clip ? intersect(host.clip, abs) : abs;
        let subImage: Record<string, string> | undefined;
        if (kindOf(node.control) === 'button' && nested.some((c) => c.key.text.toLowerCase() === 'subimage')) {
          const button = withRuntime(ownProps, host, node.keyPath);
          const armed = ctx.armedId === node.id;
          const color = button.get(armed ? 'image_armedcolor' : 'image_drawcolor');
          const picture = (armed ? button.get('image_armed') : undefined) ?? button.get('image_default');
          subImage = { ...(color ? { drawcolor: color } : {}), ...(picture ? { image: picture } : {}) };
          // The picture belongs to the panel inside, not over the whole button.
          const own = picture && !button.get('image') ? imagePath(button.get('image_default') ?? '') : undefined;
          if (own) node.ops = node.ops.filter((o) => o.t !== 'image' || o.path !== own || o.nine);
        }
        const kids = nested.length
          ? place(
              nested,
              {
                x: abs.x,
                y: abs.y,
              },
              inner,
              {
                file: host.file,
                id: node.id,
                shown: node.shown,
                keyPath: node.keyPath,
                clip,
                alpha: node.alpha ?? 1,
                embed: host.embed,
                vars: host.vars,
                subImage,
              },
            )
          : [];
        // A panel whose class loads its own file at run time: that file's blocks are its children.
        const embeds = depth < 4 ? ctx.embeds?.(host.file, e.key.text) : undefined;
        const own = embeddedFileFor(ownProps.get('controlname'), e.key.text);
        // Below, when the game sets keys on it.
        const loads = embeds?.some((x) => x.file === own) ? undefined : own;
        const loadedText = loads && loads !== host.file && depth < 4 ? ctx.readText(loads) : undefined;
        const loadedTop = loadedText !== undefined ? parseCached(loadedText).roots.find((n) => n.children) : undefined;
        if (loads && loadedTop?.children) {
          depth++;
          const blocks = activeEntries(loadedTop, ctx.env).filter((c) => c.children);
          kids.push(
            ...place(
              blocks,
              {
                x: abs.x,
                y: abs.y,
              },
              inner,
              {
                file: loads,
                id: node.id,
                shown: node.shown,
                keyPath: [loadedTop.key.text],
                clip,
                alpha: node.alpha ?? 1,
              },
            ).map((p) => ({
              ...p,
              order: p.order + nested.length,
            })),
          );
          depth--;
        }
        // Files the game's code loads into this panel (a playlist's entries, the wave's enemy counters).
        embeds?.forEach((embed, copy) => {
          const sub = embed.file === host.file ? undefined : panelDoc(ctx.readText, embed.file);
          if (!sub?.top.children) return;
          for (const [n, at] of sub.from) origins.set(n, at);
          const at = embed.at
            ? {
                x: Math.trunc(embed.at.x * scale),
                y: Math.trunc(embed.at.y * scale),
                w: Math.trunc(embed.at.w * scale),
                h: Math.trunc(embed.at.h * scale),
              }
            : inner;
          const vars = embed.vars ? new Map([...(host.vars ?? ctx.vars), ...Object.entries(embed.vars)]) : host.vars;
          depth++;
          kids.push(
            ...place(
              activeEntries(sub.top, ctx.env).filter((c) => c.children),
              { x: abs.x + at.x, y: abs.y + at.y },
              { x: 0, y: 0, w: at.w, h: at.h },
              {
                file: embed.file,
                id: node.id,
                shown: node.shown,
                keyPath: [sub.top.key.text],
                clip,
                alpha: node.alpha ?? 1,
                embed,
                vars,
              },
            ).map((p) => ({ ...p, order: p.order + (copy + 1) * 1000 })),
          );
          depth--;
        });
        return {
          node,
          order,
          kids,
        };
      });
    };

    // Siblings paint lowest `zpos` first; a panel's children paint after it. On a tie the later block is
    // above, except over 0: a new panel starts at 0 and VGUI's `SetZPos` moves it up only past lower ones,
    // so it stops below the panels already there (why "Mann Up" is not behind the side panel's background).
    const flatten = (placed: Placed[], into: PanelNode[]) => {
      [...placed]
        .sort((a, b) => a.node.z - b.node.z || (a.node.z > 0 ? b.order - a.order : a.order - b.order))
        .forEach((p) => {
          into.push(p.node);
          flatten(p.kids, into);
        });
    };

    const frameHost: Host = {
      file,
      id: frameId,
      shown: true,
      keyPath: [top.key.text],
      alpha: 1,
    };
    const nodes: PanelNode[] = [];
    if (frameProps) {
      const frame = make(frameEntry, frameProps, frameLocal, true, frameHost);
      nodes.push(frame);
      frameHost.shown = frame.shown;
      frameHost.alpha = frame.alpha ?? 1;
    }
    flatten(
      place(
        children,
        {
          x: originX,
          y: originY,
        },
        {
          x: 0,
          y: 0,
          w: frameLocal.w,
          h: frameLocal.h,
        },
        frameHost,
      ),
      nodes,
    );

    groups.push({
      z: frameProps ? frameProps.num('zpos', 0) : 0,
      order,
      nodes,
    });
  });

  groups.sort(paintOrder(files, groups));
  const out: PanelNode[] = groups.flatMap((g) => g.nodes);
  return {
    screen: ctx.screen,
    nodes: out,
    images: [...images],
  };
}

/** Topmost shown panel under a point (in scene pixels), excluding full-bleed frames. */
export function hitTest(scene: Scene, x: number, y: number): PanelNode | undefined {
  for (let i = scene.nodes.length - 1; i >= 0; i--) {
    const n = scene.nodes[i];
    if (!n.shown) continue;
    const r = n.rect;
    if (x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h) {
      if (n.isFrame && r.w >= scene.screen.w - 1 && r.h >= scene.screen.h - 1) continue;
      return n;
    }
  }
  return undefined;
}
