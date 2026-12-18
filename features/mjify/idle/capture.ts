/**
 * Draws the part of the page the takeover will cover into a square canvas (spec 8.2). The page is split into groups,
 * each a DOM subtree captured on its own: the base (the document in flow) and the layers the browser positions
 * against the window. Canvases are read directly rather than through the DOM image. The clone runs as a series of
 * short tasks and stops when the signal aborts.
 */
import { redrawCanvasNow } from '@/lib/render/canvas-redraw';
import {
  CAPTURE_DEADLINE_MS,
  CAPTURE_MAX_DEFINITIONS,
  CAPTURE_MAX_CONTROL_PARTS,
  CAPTURE_MAX_FIRST_LETTERS,
  CAPTURE_MAX_LAYERS,
  CAPTURE_MAX_NODES,
  CAPTURE_MAX_REACH,
  CAPTURE_MAX_SCALE,
  CAPTURE_MAX_SCAN,
  CAPTURE_MAX_SIDE,
  CAPTURE_MEDIA_TIMEOUT_MS,
  CAPTURE_REDRAW_MS,
  CAPTURE_YIELD_EVERY,
} from '../engine/constants';
import { handled } from '../engine/handled';
import { collectImageSources, createImageFetch, embedCssImages } from './capture-images';
import {
  alphaOf,
  applyCover,
  baseOverLayer,
  coverHidesLayer,
  firstLetterHosts,
  type FirstPseudo,
  fontFaceRules,
  faceIdentity,
  familiesNotDrawn,
  familyList,
  fontFamilyNames,
  hitGrid,
  hitPoint,
  isCover,
  keepsScale,
  keepsWhole,
  GRID_PROBE_SIZES,
  laidOutInDevicePixels,
  layoutPx,
  layoutSizesIn,
  measuredOffset,
  withVariables,
  measuredPx,
  nearSide,
  leadingWebFamilies,
  numberLineHeightUnits,
  localReferences,
  marginPins,
  movedBy,
  nestedSelector,
  paintOrder,
  probeText,
  probeWeight,
  projects,
  partInFront,
  pastGrid,
  type Reach,
  REPLACED_TAGS,
  rotateOf,
  scaleOf,
  shadowReach,
  reachesBehindViewer,
  renderingMarks,
  shieldInnerReferences,
  wholePictureSide,
  showsBack,
  stickyBudget,
  withFailedFontFaces,
  type FlowChild,
  type FontFaceRule,
  type MarginPin,
} from './capture-plan';

/** Marks the takeover's own canvases, which a capture taken while one shows leaves out. */
export const OVERLAY_ATTR = 'data-mjify-overlay';

export interface PageCapture {
  canvas: HTMLCanvasElement;
  /** Edge of `canvas` in device pixels. */
  side: number;
  scale: number;
  /** The square on the page in CSS pixels. */
  rect: { left: number; top: number; size: number };
  /**
   * The layers drawn over the page that the window holds in place (fixed, and sticky as it stands), in CSS pixels
   * from the square's corner, cut to the square: a scroll does not move what they show.
   */
  still: { left: number; top: number; width: number; height: number }[];
}

interface Square {
  left: number;
  top: number;
  size: number;
}

interface Layer {
  el: Element;
  fixed: boolean;
  z: number;
  order: number;
  canvas: boolean;
  covers: boolean;
  /** Set after discovery: the page paints its own content over this layer. */
  under: boolean;
  plates: HTMLCanvasElement[];
}

interface Discovery {
  layers: Layer[];
  /** Absolute or fixed canvases that are not layers, in document order, with the layer that contains each. */
  plates: { canvas: HTMLCanvasElement; layer: Layer | null }[];
}

/** What the budget walk decided about one group's subtree. */
interface GroupWalk {
  omit: Set<Element>;
  pruned: Set<Element>;
  hide: Element[];
  /** Margins to pin on clones, by the element on the page (see marginPins). */
  pins: Map<Element, MarginPin>;
  /** The sides whose margin is `auto`, by the element on the page (see autoMargins). */
  autos: Map<Element, string>;
  /** The boxes that reach behind the viewer, with the part in front, by the element on the page (see frontPart). */
  planes: Map<Element, string>;
  /** How far a layer draws past its own box inside the square (a shadow, an outline, a box that hangs off it). */
  ink: Reach;
  /** Line heights to write on clones, in CSS pixels, by the element on the page (see lineHeightAsLaidOut). */
  leads: Map<Element, number>;
  /** The boxes walked, parents first, with the font each sets its text in (see renderingMarks). */
  texts: { el: Element; parent: number; rendering: string; font: string }[];
  /** Sizes to write on clones, as `width,height` with either left empty, by the element on the page (see measuredPx). */
  sizes: Map<Element, string>;
  /** The offsets to make `auto` on clones, by the element on the page (see nearSide). */
  holds: Map<Element, string>;
  /** The scrolling boxes whose scrollbars take no room on the page (see barless). */
  bare: Set<Element>;
  /** The pruned boxes whose generated box would, emptied, carry its margin out through them (see opened). */
  sealed: Set<Element>;
  /** The children of a scrolled box that the library does not move by its scroll, and how far it is scrolled. */
  shifts: Map<Element, string>;
}

const MARK = 'data-mjify-cap';
const PIN = 'data-mjify-pin';
/** The sides whose margin is `auto`, to give the clone. */
const AUTO = 'data-mjify-auto';
/** On a box that reaches behind the viewer: the part in front and the box's size, for planeAsPicture. */
const PLANE = 'data-mjify-plane';
/**
 * On a box whose `::first-letter` or `::first-line` the capture reproduces: its indices in the capture's list,
 * space-separated. Stays on the clone.
 */
const LETTER = 'data-mjify-letter';
/** On a form field: the indices of the parts the page styles, space-separated (see controlParts). */
const PART = 'data-mjify-part';
const FAMILY = 'data-mjify-family';
/** The line height the page lays the box out with, where the copied one would be laid out differently. */
const LEAD = 'data-mjify-lead';
/** On a box the browser draws from a whole pixel: how far that is from where the layout puts it. */
const SNAP = 'data-mjify-snap';
/** The `text-rendering` to give the clone (see renderingMarks). */
const RENDER = 'data-mjify-render';
/** The width and height the page laid the box out with, where the computed ones are too coarse (see measuredPx). */
const SIZE = 'data-mjify-size';
const LOGICAL_INSETS = ['inset-block-start', 'inset-block-end', 'inset-inline-start', 'inset-inline-end'];
/** On a tick box, a radio button or an option whose state is not its attribute's: `on` or `off` (see fieldStates). */
const STATE = 'data-mjify-state';
/**
 * The offsets to leave to the layout, where the opposite one places the box more finely (see nearSide), and as
 * `side=value` those to give as the box is placed (see measuredOffset).
 */
const HOLD = 'data-mjify-hold';
/** On a scrolling box whose scrollbars take no room on the page: the copy draws it without them (see barless). */
const BARE = 'data-mjify-bare';
const SEAL = 'data-mjify-seal';
/** On a child of a scrolled box: the box's scroll, `left top`, which the copy moves it back by. */
const SHIFT = 'data-mjify-shift';
/** Each pair of opposite offsets, with the margins beside them, the size between them and the borders they start at. */
const HOLDS = [
  ['top', 'bottom', 'margin-top', 'margin-bottom', 'height', 'border-top-width', 'border-bottom-width'],
  ['left', 'right', 'margin-left', 'margin-right', 'width', 'border-left-width', 'border-right-width'],
] as const;
const MATHML = 'http://www.w3.org/1998/Math/MathML';
const MATH_TABLE_PARTS = new Set(['math', 'mtable', 'mtr', 'mtd']);
const pinValue = (v: number | undefined) => (v === undefined ? '' : String(Math.round(v * 1000) / 1000));

/**
 * The `@font-face` rules the captures of this page load have embedded, and the families they were looked up for.
 * The library embeds only the families a capture's text names, so a later capture skips the stylesheet scan and
 * the font downloads only while it names no family the earlier ones did not: a list scrolled to its first name in
 * another font would otherwise be drawn in the fallback.
 */
let fontFaces: Set<string> | null = null;
const fontFamiliesMet = new Set<string>();
/** Passed where no rule is kept. The library skips its font step for good on `false`, before a clone can ask. */
const NO_FONT_FACES = '/* no web font */';

const intersects = (r: DOMRect, s: Square) =>
  r.right > s.left && r.left < s.left + s.size && r.bottom > s.top && r.top < s.top + s.size;

const hasArea = (r: DOMRect) => r.width > 0 && r.height > 0;

const outside = (r: DOMRect, s: Square) => hasArea(r) && !intersects(r, s);

/** Where its own transform puts a box: the rectangle around its four corners. */
function carriedRect(box: DOMRect, s: CSSStyleDeclaration): DOMRect {
  let matrix: DOMMatrixReadOnly;
  try {
    matrix = new DOMMatrixReadOnly(s.transform);
  } catch {
    return box;
  }
  const [ox = 0, oy = 0] = s.transformOrigin.split(' ').map(px);
  const [tx = 0, ty = 0] = s.translate === 'none' ? [] : s.translate.split(' ').map(px);
  const corners = [
    [0, 0],
    [box.width, 0],
    [0, box.height],
    [box.width, box.height],
  ].map(([x, y]) => matrix.transformPoint(new DOMPoint(x! - ox, y! - oy)));
  const xs = corners.map((p) => p.x + ox + tx);
  const ys = corners.map((p) => p.y + oy + ty);
  const [left, top] = [Math.min(...xs), Math.min(...ys)];
  return new DOMRect(box.left + left, box.top + top, Math.max(...xs) - left, Math.max(...ys) - top);
}

/**
 * The generated boxes a positioned box places by their own offsets: a rule that a header hangs under itself, a
 * marker beside a card, a sheet of decoration a scroll animation carries down the page. They have no rectangle to
 * ask for, so each is worked out from its computed offsets, size and transform, against the padding edge of the box
 * that makes it. A box that clips its content shows none outside itself.
 */
function generatedRects(el: Element, rect: DOMRect, style: CSSStyleDeclaration): DOMRect[] {
  if (style.position === 'static' || style.overflowX !== 'visible' || style.overflowY !== 'visible') return [];
  const out: DOMRect[] = [];
  for (const pseudo of ['::before', '::after']) {
    const s = getComputedStyle(el, pseudo);
    if (s.content === 'none' || s.content === 'normal' || s.position !== 'absolute') continue;
    if (s.display === 'none' || s.visibility !== 'visible') continue;
    const sides = (a: string, b: string) => (s.boxSizing === 'border-box' ? 0 : px(a) + px(b));
    const width = px(s.width) + sides(s.paddingLeft, s.paddingRight) + sides(s.borderLeftWidth, s.borderRightWidth);
    const height = px(s.height) + sides(s.paddingTop, s.paddingBottom) + sides(s.borderTopWidth, s.borderBottomWidth);
    if (!(width > 0) || !(height > 0)) continue;
    const box = new DOMRect(
      rect.left + el.clientLeft + px(s.left) + px(s.marginLeft),
      rect.top + el.clientTop + px(s.top) + px(s.marginTop),
      width,
      height,
    );
    out.push(s.transform === 'none' && s.translate === 'none' ? box : carriedRect(box, s));
  }
  return out;
}

const containsSquare = (r: DOMRect, s: Square) =>
  r.left <= s.left && r.top <= s.top && r.right >= s.left + s.size && r.bottom >= s.top + s.size;

function isVisible(el: Element): boolean {
  // The options are newer than the DOM typings.
  const check = (el as { checkVisibility?: (o: object) => boolean }).checkVisibility;
  return (
    check?.call(el, {
      checkOpacity: true,
      checkVisibilityCSS: true,
      opacityProperty: true,
      visibilityProperty: true,
    }) ?? true
  );
}

const zIndexOf = (style: CSSStyleDeclaration) => {
  const z = Number.parseInt(style.zIndex, 10);
  return Number.isFinite(z) ? z : 0;
};

const depthOf = (el: Element) => {
  let d = 0;
  for (let p = el.parentElement; p; p = p.parentElement) d++;
  return d;
};

/** Ancestors of `el` below `stop` (exclusive), as elements. */
function ancestorsBelow(el: Element, stop: Element, into: Set<Element>) {
  for (let p = el.parentElement; p && p !== stop; p = p.parentElement) into.add(p);
}

const outermostFirst = (els: Iterable<Element>) => [...els].sort((a, b) => depthOf(a) - depthOf(b));

/** Whether `root` or an element between it and `el` has a background image (a picture or a gradient). */
function hasPaintedAncestor(el: Element, root: Element): boolean {
  for (let p = el.parentElement; p; p = p.parentElement) {
    if (getComputedStyle(p).backgroundImage !== 'none') return true;
    if (p === root) break;
  }
  return false;
}

const DRAWN_TAGS = new Set(['IMG', 'SVG', 'CANVAS', 'VIDEO', 'PICTURE']);

/** Whether a box draws anything: content, a picture, a background, a border, a shadow, an outline, a generated box. */
function paintsSomething(el: Element, style: CSSStyleDeclaration): boolean {
  if (el.childNodes.length > 0 || DRAWN_TAGS.has(el.tagName.toUpperCase())) return true;
  if (style.backgroundImage !== 'none' || alphaOf(style.backgroundColor) > 0) return true;
  if (style.boxShadow !== 'none' || (style.outlineStyle !== 'none' && px(style.outlineWidth) > 0)) return true;
  const border =
    px(style.borderTopWidth) + px(style.borderRightWidth) + px(style.borderBottomWidth) + px(style.borderLeftWidth);
  if (border > 0) return true;
  for (const pseudo of ['::before', '::after']) {
    const content = getComputedStyle(el, pseudo).content;
    if (content !== 'none' && content !== 'normal') return true;
  }
  return false;
}

const crosses = (a: DOMRect, b: DOMRect) =>
  a.right > b.left && a.left < b.right && a.bottom > b.top && a.top < b.bottom;

/**
 * Whether the page paints something under a canvas before it reaches the canvas's own boxes: an earlier sibling of
 * the canvas, or of a box that holds it below `root`, that lies across it (the dial behind a WebGL figure, a line
 * of text). A plate is drawn before the picture of everything else, so such a canvas as a plate would end up under
 * that sibling.
 */
function hasEarlierPaint(canvas: Element, root: Element, layerEls: ReadonlySet<Element>): boolean {
  const area = canvas.getBoundingClientRect();
  for (let el: Element = canvas; el !== root && el.parentElement; el = el.parentElement) {
    // A box placed below its stacking context's content is painted before its earlier siblings, not after them:
    // only one placed as low or lower is under it.
    const placed = getComputedStyle(el);
    const below = placed.position !== 'static' && Number(placed.zIndex) < 0 ? Number(placed.zIndex) : null;
    for (let node = el.previousSibling; node; node = node.previousSibling) {
      if (node.nodeType === 3) {
        if (below !== null || !/\S/.test((node as Text).data)) continue;
        const range = document.createRange();
        range.selectNodeContents(node);
        const r = range.getBoundingClientRect();
        if (hasArea(r) && crosses(r, area)) return true;
        continue;
      }
      if (node.nodeType !== 1) continue;
      const sib = node as Element;
      // A layer is drawn by itself, in its own place in the order.
      if (layerEls.has(sib)) continue;
      const r = sib.getBoundingClientRect();
      if (!hasArea(r) || !crosses(r, area)) continue;
      const style = getComputedStyle(sib);
      if (style.position === 'fixed' || !isVisible(sib)) continue;
      if (below !== null && !(style.position !== 'static' && Number(style.zIndex) <= below)) continue;
      if (paintsSomething(sib, style)) return true;
    }
  }
  return false;
}

const FONT_PROBE_TEXT = 'AaBbGgMmWw0123 fi';

/** What the browser says of each face it knows: `loaded` where any face of that identity is. */
function faceStatuses(): Map<string, string> {
  const out = new Map<string, string>();
  for (const face of document.fonts) {
    const key = faceIdentity({ family: face.family, style: face.style, weight: face.weight, range: face.unicodeRange });
    if (out.get(key) !== 'loaded') out.set(key, face.status);
  }
  return out;
}

const FONT_PROBE_SCAN = 200_000;

/** The code points of the page's text, in the order met, from its first `FONT_PROBE_SCAN` characters. */
function pageCodePoints(): Set<number> {
  const text = document.body.textContent ?? '';
  const seen = new Set<number>();
  let read = 0;
  for (const ch of text) {
    seen.add(ch.codePointAt(0)!);
    if (++read >= FONT_PROBE_SCAN) break;
  }
  return seen;
}

/**
 * Which of these faces the page draws text in. A face the browser gave up on (`font-display: optional` that arrived
 * late) or has not loaded is still in the stylesheet, and embedded in a capture it would apply there. A face the
 * browser has not loaded is not in use, and is not measured: measuring would fetch it. For the others, text set in
 * the face is as wide as the same text without it exactly when the page does not use the face. Each is measured with
 * the page's own characters of its range, where the page has any.
 */
function facesInUse(all: readonly FontFaceRule[]): Set<FontFaceRule> {
  const statuses = faceStatuses();
  const seen = pageCodePoints();
  const rules = all.filter((rule) => (statuses.get(faceIdentity(rule)) ?? 'loaded') === 'loaded');
  const host = document.createElement('div');
  host.setAttribute('aria-hidden', 'true');
  host.style.cssText =
    'position:absolute;left:-9999px;top:0;visibility:hidden;pointer-events:none;white-space:nowrap;font-size:64px;line-height:1';
  const span = (family: string, rule: FontFaceRule) => {
    const el = document.createElement('span');
    el.textContent = probeText(rule.range, FONT_PROBE_TEXT, seen);
    el.style.fontFamily = family;
    el.style.fontStyle = rule.style;
    el.style.fontWeight = probeWeight(rule.weight);
    host.append(el, document.createElement('br'));
    return el;
  };
  const probes = rules.map((rule) => ({
    rule,
    pairs: ['monospace', 'serif'].map((generic) => [span(`"${rule.family}", ${generic}`, rule), span(generic, rule)]),
  }));
  document.body.append(host);
  const used = new Set<FontFaceRule>();
  for (const { rule, pairs } of probes) {
    if (pairs.some(([a, b]) => a!.getBoundingClientRect().width !== b!.getBoundingClientRect().width)) used.add(rule);
  }
  host.remove();
  return used;
}

const SVG_NS = 'http://www.w3.org/2000/svg';
const XLINK_NS = 'http://www.w3.org/1999/xlink';
const REFERRING_ATTRIBUTES = [
  'fill',
  'stroke',
  'filter',
  'mask',
  'clip-path',
  'marker-start',
  'marker-mid',
  'marker-end',
  'style',
];
const REFERRING = `${REFERRING_ATTRIBUTES.map((name) => `[${name}*="url("]`).join(',')},[*|href^="#"]`;
/** What a copied definition is drawn with; a stylesheet may have set it, and the capture has no stylesheet. */
const DEFINITION_STYLE = [
  'stop-color',
  'stop-opacity',
  'flood-color',
  'flood-opacity',
  'lighting-color',
  'color-interpolation-filters',
  'fill',
  'fill-opacity',
  'fill-rule',
  'clip-rule',
  'stroke',
  'stroke-opacity',
  'stroke-width',
  'stroke-linecap',
  'stroke-linejoin',
  'stroke-dasharray',
  'opacity',
];

/** The ids `root` and the elements under it point at: `url(#id)` in a paint or a style, `href="#id"` on SVG. */
function referencedIds(root: Element): string[] {
  const ids = new Set<string>();
  const read = (el: Element) => {
    for (const name of REFERRING_ATTRIBUTES) {
      const value = el.getAttribute(name);
      if (value && value.includes('#')) for (const id of localReferences(value)) ids.add(id);
    }
    if (el.namespaceURI !== SVG_NS) return;
    const href = el.getAttribute('href') ?? el.getAttributeNS(XLINK_NS, 'href');
    if (href && href.startsWith('#')) ids.add(href.slice(1));
  };
  read(root);
  for (const el of root.querySelectorAll(REFERRING)) read(el);
  return [...ids];
}

/** The definitions that are drawn with the style they have where they are defined. */
const STYLED_WHERE_DEFINED = new Set([
  'linearGradient',
  'radialGradient',
  'pattern',
  'filter',
  'clipPath',
  'mask',
  'marker',
]);

/**
 * A gradient, pattern or filter may be defined once for a page, outside the subtree a capture clones (a pinned hero
 * filled from a shared `<defs>`). The clone would point at nothing and paint nothing, so each definition the capture
 * refers to and does not hold is copied into it, with the definitions those refer to.
 */
function adoptDefinitions(svg: SVGSVGElement): void {
  const doc = svg.ownerDocument;
  const pending = referencedIds(svg);
  const seen = new Set<string>();
  let defs: Element | null = null;
  let adopted = 0;
  while (pending.length && adopted < CAPTURE_MAX_DEFINITIONS) {
    const id = pending.pop()!;
    if (seen.has(id)) continue;
    seen.add(id);
    const live = document.getElementById(id);
    if (!(live instanceof SVGElement)) continue;
    if (svg.querySelector(`[id="${CSS.escape(id)}"]`)) continue;
    const copy = doc.importNode(live, true);
    // What a `<use>` draws (a symbol, a shape) takes its paint from the `<use>`, not from where it is defined.
    const from = STYLED_WHERE_DEFINED.has(live.localName) ? [live, ...live.querySelectorAll('*')] : [];
    const to = [copy, ...copy.querySelectorAll('*')];
    for (let i = 0; i < from.length; i++) {
      const computed = getComputedStyle(from[i]!);
      const style = (to[i] as SVGElement | undefined)?.style;
      if (!style) continue;
      for (const prop of DEFINITION_STYLE) {
        const value = computed.getPropertyValue(prop);
        if (value) style.setProperty(prop, value);
      }
    }
    // What a `<use>` draws may name the page's custom properties, which a clone does not carry (styleProperties).
    // Each one it names goes on the copy, with the value it has where the shape is defined.
    if (!from.length) {
      const computed = getComputedStyle(live);
      for (const [, name] of copy.outerHTML.matchAll(/var\(\s*(--[\w-]+)/g)) {
        const value = computed.getPropertyValue(name!);
        if (value) (copy as SVGElement).style.setProperty(name!, value);
      }
    }
    if (!defs) {
      defs = doc.createElementNS(SVG_NS, 'defs');
      svg.insertBefore(defs, svg.firstChild);
    }
    defs.appendChild(copy);
    adopted++;
    pending.push(...referencedIds(copy));
  }
}

/** What the flat copy of a box drawn as a picture gives up: its place and its effects stay with the box. */
const LAID_FLAT: [string, string][] = [
  ['position', 'relative'],
  ['top', 'auto'],
  ['right', 'auto'],
  ['bottom', 'auto'],
  ['left', 'auto'],
  ['float', 'none'],
  ['margin-top', '0px'],
  ['margin-right', '0px'],
  ['margin-bottom', '0px'],
  ['margin-left', '0px'],
  ['transform', 'none'],
  ['translate', 'none'],
  ['rotate', 'none'],
  ['scale', 'none'],
  ['opacity', '1'],
  ['filter', 'none'],
  ['backdrop-filter', 'none'],
  ['clip-path', 'none'],
  ['mask-image', 'none'],
  ['-webkit-mask-image', 'none'],
  ['mix-blend-mode', 'normal'],
];

/** What a box drawn as a picture no longer draws itself. */
const DRAWN_IN_PICTURE: [string, string][] = [
  ['background', 'none'],
  ['border-color', 'transparent'],
  ['box-shadow', 'none'],
  ['outline-style', 'none'],
];

const LOGICAL_PLACE = [
  'margin-inline-start',
  'margin-inline-end',
  'margin-block-start',
  'margin-block-end',
  'inset-block-start',
  'inset-block-end',
  'inset-inline-start',
  'inset-inline-end',
];

/**
 * Draws the clone of a box that reaches behind the viewer as a picture of itself (see frontPart). The picture is the
 * box laid flat, with everything in it, cut to the part in front of the eye; the box keeps its place, its transform
 * and its effects and holds only the picture, so nothing it draws reaches the eye. `css` is the capture's style sheet
 * (the generated boxes and the fonts), which the picture carries too when its content uses it.
 */
function planeAsPicture(el: HTMLElement, css: string): void {
  const [x = 0, y = 0, width = 0, height = 0, fullWidth = 0, fullHeight = 0] = (el.getAttribute(PLANE) ?? '')
    .split(' ')
    .map(Number);
  el.removeAttribute(PLANE);
  if (width <= 0 || height <= 0) return;
  const doc = el.ownerDocument;
  const flat = el.cloneNode(true) as HTMLElement;
  for (const prop of LOGICAL_PLACE) flat.style.removeProperty(prop);
  for (const [prop, value] of LAID_FLAT) flat.style.setProperty(prop, value);

  const picture = doc.createElementNS(SVG_NS, 'svg');
  picture.setAttribute('width', String(width));
  picture.setAttribute('height', String(height));
  picture.setAttribute('viewBox', `${x} ${y} ${width} ${height}`);
  const styled = [flat, ...flat.querySelectorAll('[class]')].some((node) =>
    [...node.classList].some((name) => css.includes(`.${name}:`)),
  );
  if (css && (styled || /\S/.test(flat.textContent ?? ''))) {
    picture.appendChild(doc.createElementNS(SVG_NS, 'style')).textContent = css;
  }
  const holder = picture.appendChild(doc.createElementNS(SVG_NS, 'foreignObject'));
  holder.setAttribute('width', String(fullWidth));
  holder.setAttribute('height', String(fullHeight));
  holder.appendChild(flat);
  adoptDefinitions(picture);

  const img = doc.createElement('img');
  img.alt = '';
  // Placed from the box's padding edge; the part is measured from its border edge.
  const left = x - px(el.style.borderLeftWidth);
  const top = y - px(el.style.borderTopWidth);
  img.setAttribute(
    'style',
    `position:absolute;left:${left}px;top:${top}px;width:${width}px;height:${height}px;max-width:none;margin:0`,
  );
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(new XMLSerializer().serializeToString(picture))}`;
  el.replaceChildren(img);
  // The class names the box's generated content, which is in the picture.
  el.removeAttribute('class');
  for (const [prop, value] of DRAWN_IN_PICTURE) el.style.setProperty(prop, value);
}

/** What a `::first-letter` rule may set and a capture reproduces. */
const FIRST_LETTER_STYLE = [
  'float',
  'font-family',
  'font-size',
  'font-weight',
  'font-style',
  'font-stretch',
  'line-height',
  'letter-spacing',
  'font-variant-caps',
  'font-feature-settings',
  'text-transform',
  'text-decoration-line',
  'text-shadow',
  'vertical-align',
  'color',
  'background-color',
  'background-image',
  'background-clip',
  'box-shadow',
  ...['top', 'right', 'bottom', 'left'].flatMap((side) => [
    `margin-${side}`,
    `padding-${side}`,
    `border-${side}-width`,
    `border-${side}-style`,
    `border-${side}-color`,
  ]),
];

/**
 * What a `::first-line` rule may set and a capture reproduces: a lede whose first line is set in small capitals, in
 * another colour, wraps its paragraph at other words without it.
 */
const FIRST_LINE_STYLE = [
  'font-family',
  'font-size',
  'font-weight',
  'font-style',
  'font-stretch',
  'font-variant-caps',
  'font-feature-settings',
  'font-variation-settings',
  'line-height',
  'letter-spacing',
  'word-spacing',
  'text-transform',
  'text-decoration-line',
  'text-decoration-style',
  'text-decoration-color',
  'text-shadow',
  'color',
  'background-color',
  'background-image',
];

const FIRST_STYLE: Record<FirstPseudo, string[]> = {
  '::first-letter': FIRST_LETTER_STYLE,
  '::first-line': FIRST_LINE_STYLE,
};

type FirstHost = [selector: string, pseudo: FirstPseudo];

/** The first-letter and first-line selectors of a stylesheet, kept until its rule count changes. */
const firstLetterSheets = new WeakMap<CSSStyleSheet, { rules: number; hosts: FirstHost[] }>();

function collectFirstLetterHosts(rules: CSSRuleList, parent: string, into: FirstHost[]): void {
  for (const rule of rules) {
    if (rule instanceof CSSStyleRule) {
      const selector = nestedSelector(rule.selectorText, parent);
      for (const pseudo of ['::first-letter', '::first-line'] as const) {
        if (!selector.includes(pseudo.slice(2))) continue;
        for (const host of firstLetterHosts(selector, pseudo)) into.push([host, pseudo]);
      }
      if (rule.cssRules?.length) collectFirstLetterHosts(rule.cssRules, selector, into);
    } else if (rule instanceof CSSImportRule) {
      try {
        if (rule.styleSheet) collectFirstLetterHosts(rule.styleSheet.cssRules, parent, into);
      } catch {
        // A stylesheet of another origin cannot be read.
      }
    } else if ('cssRules' in rule) {
      collectFirstLetterHosts((rule as CSSGroupingRule).cssRules, parent, into);
    }
  }
}

interface FirstLetter {
  el: Element;
  pseudo: FirstPseudo;
  /** The declarations of the pseudo-element. */
  css: string;
  families: string[];
  /** The box's text fill is its text colour, in the box and in its first letter. */
  fillFollowsColor: boolean;
}

/** What the page may set on a text field's placeholder and a capture reproduces. */
const PLACEHOLDER_STYLE = [
  'color',
  '-webkit-text-fill-color',
  'opacity',
  'font-family',
  'font-size',
  'font-style',
  'font-weight',
  'font-stretch',
  'letter-spacing',
  'text-transform',
  'text-shadow',
];

/** The same for the button of a file field. */
const FILE_BUTTON_STYLE = [
  'appearance',
  'display',
  'box-sizing',
  'width',
  'height',
  'color',
  '-webkit-text-fill-color',
  'background-color',
  'background-image',
  'border-top-width',
  'border-right-width',
  'border-bottom-width',
  'border-left-width',
  'border-top-style',
  'border-right-style',
  'border-bottom-style',
  'border-left-style',
  'border-top-color',
  'border-right-color',
  'border-bottom-color',
  'border-left-color',
  'border-top-left-radius',
  'border-top-right-radius',
  'border-bottom-right-radius',
  'border-bottom-left-radius',
  'padding-top',
  'padding-right',
  'padding-bottom',
  'padding-left',
  'margin-top',
  'margin-right',
  'margin-bottom',
  'margin-left',
  'font-family',
  'font-size',
  'font-style',
  'font-weight',
  'font-stretch',
  'line-height',
  'letter-spacing',
  'text-transform',
  'box-shadow',
  'opacity',
];

interface ControlPart {
  el: Element;
  /** `::placeholder` or `::file-selector-button`. */
  pseudo: string;
  /** Its declarations. */
  css: string;
  families: string[];
}

/**
 * The fields whose state the page holds apart from their attributes, which are all a clone has: a box ticked or a
 * choice made since the page loaded. The clone would show the page as it loaded.
 */
function fieldStates(root: Element): Map<Element, 'on' | 'off'> {
  const out = new Map<Element, 'on' | 'off'>();
  for (const el of root.querySelectorAll('input, option')) {
    if (el instanceof HTMLOptionElement) {
      if (el.selected !== el.hasAttribute('selected')) out.set(el, el.selected ? 'on' : 'off');
    } else if (el instanceof HTMLInputElement && (el.type === 'checkbox' || el.type === 'radio')) {
      if (el.checked !== el.hasAttribute('checked')) out.set(el, el.checked ? 'on' : 'off');
    }
  }
  return out;
}

/** The parts of a slider the page draws itself (`appearance: none`). */
const RANGE_PARTS = ['::-webkit-slider-runnable-track', '::-webkit-slider-thumb'];

interface PartRule {
  /** The selectors of the boxes the rule styles the part of. */
  hosts: string[];
  pseudo: string;
  /** Its declarations. */
  css: string;
  /** The media and support conditions it is inside, as `media` or `supports` and the condition. */
  conditions: [kind: 'media' | 'supports', condition: string][];
}

/** The rules of a stylesheet that style a slider's parts, kept until its rule count changes. */
const partSheets = new WeakMap<CSSStyleSheet, { rules: number; found: PartRule[] }>();

function collectPartRules(rules: CSSRuleList, parent: string, conditions: PartRule['conditions'], into: PartRule[]) {
  for (const rule of rules) {
    if (rule instanceof CSSStyleRule) {
      const selector = nestedSelector(rule.selectorText, parent);
      for (const pseudo of RANGE_PARTS) {
        if (!selector.includes(pseudo)) continue;
        const hosts = firstLetterHosts(selector, pseudo);
        // An image by address could not be loaded inside the picture.
        if (hosts.length && !rule.style.cssText.includes('url(')) {
          into.push({ hosts, pseudo, css: rule.style.cssText, conditions });
        }
      }
      if (rule.cssRules?.length) collectPartRules(rule.cssRules, selector, conditions, into);
    } else if (rule instanceof CSSImportRule) {
      try {
        if (rule.styleSheet) collectPartRules(rule.styleSheet.cssRules, parent, conditions, into);
      } catch {
        // A stylesheet of another origin cannot be read.
      }
    } else if (rule instanceof CSSMediaRule) {
      collectPartRules(rule.cssRules, parent, [...conditions, ['media', rule.media.mediaText]], into);
    } else if (rule instanceof CSSSupportsRule) {
      collectPartRules(rule.cssRules, parent, [...conditions, ['supports', rule.conditionText]], into);
    } else if ('cssRules' in rule) {
      collectPartRules((rule as CSSGroupingRule).cssRules, parent, conditions, into);
    }
  }
}

/**
 * The rules that style a slider's track and thumb. The browser reports those parts' style as the slider's own, so
 * they are read from the sheets, in their order, and those whose conditions do not hold are left out.
 */
function partRules(): PartRule[] {
  const out: PartRule[] = [];
  for (const sheet of [...document.styleSheets, ...(document.adoptedStyleSheets ?? [])]) {
    let rules: CSSRuleList;
    try {
      rules = sheet.cssRules;
    } catch {
      continue;
    }
    let known = partSheets.get(sheet);
    if (!known || known.rules !== rules.length) {
      known = { rules: rules.length, found: [] };
      collectPartRules(rules, '', [], known.found);
      partSheets.set(sheet, known);
    }
    out.push(...known.found);
  }
  return out.filter((rule) =>
    rule.conditions.every(([kind, condition]) =>
      kind === 'media' ? !condition || window.matchMedia(condition).matches : CSS.supports(condition),
    ),
  );
}

/** The fields whose editable part Chromium gives a width of its own (see zoomShortfall). */
const DATE_FIELDS = new Set(['date', 'time', 'datetime-local', 'month', 'week']);

/**
 * By how many CSS pixels the editable part of a date or time field is narrower under `zoom` than without one, on a
 * whole pixel of the picture. Chromium gives that part a width of its own, the widest text of each of its fields and
 * two pixels of padding for each, and takes those two pixels at the screen's density whatever the zoom, while the
 * padding it stands for is zoomed. In a copy laid out at three times the part of a time field is twelve pixels of the
 * picture short: the end of its text is cut and its clock stands four CSS pixels early. It is measured, not derived,
 * on two copies of the field with no text size, so a browser that zooms the allowance measures nothing.
 */
function zoomShortfall(el: HTMLInputElement, zoom: number): number {
  const host = document.createElement('div');
  host.style.cssText = 'position:fixed;left:0;top:0;visibility:hidden;pointer-events:none;contain:layout style';
  const lang = el.closest('[lang]')?.getAttribute('lang');
  const widths = [1, zoom].map((z) => {
    const row = host.appendChild(document.createElement('div'));
    row.style.cssText = `zoom:${z};width:max-content`;
    // What a hundred pixels measure under the zoom: browsers have reported a zoomed box both ways.
    const rule = row.appendChild(document.createElement('div'));
    rule.style.cssText = 'width:100px;height:0';
    const probe = el.cloneNode(false) as HTMLInputElement;
    for (const name of ['id', 'name', 'class', 'style', 'autofocus']) probe.removeAttribute(name);
    if (lang) probe.setAttribute('lang', lang);
    probe.value = el.value;
    probe.style.cssText = 'all:initial!important;display:inline-flex!important;font-size:0!important';
    row.appendChild(probe);
    return () => (probe.getBoundingClientRect().width * 100) / (rule.getBoundingClientRect().width || 100);
  });
  document.documentElement.appendChild(host);
  const [plain, zoomed] = widths.map((measure) => measure());
  host.remove();
  const short = Math.round((plain - zoomed) * zoom) / zoom;
  return Number.isFinite(short) && short > 0 ? short : 0;
}

/**
 * The form fields in the window that show a part the page can style and the library does not clone: the placeholder
 * of an empty text field and the button of a file field. Without this a placeholder is set upright in the field's own
 * text colour (the clone fixes the field's text fill, which the placeholder inherits) and a file field gets the
 * browser's own button back; so does a slider the page draws, its track and its thumb. And, in a copy laid out under `zoom`, the editable part of a date or time field, which
 * is given back the width the zoom costs it (see zoomShortfall).
 */
function controlParts(zoom: number): ControlPart[] {
  const out: ControlPart[] = [];
  let sliders: PartRule[] | null = null;
  for (const el of document.body.querySelectorAll('input, textarea')) {
    if (out.length >= CAPTURE_MAX_CONTROL_PARTS) break;
    const file = el instanceof HTMLInputElement && el.type === 'file';
    const dated = zoom !== 1 && el instanceof HTMLInputElement && DATE_FIELDS.has(el.type);
    const range = el instanceof HTMLInputElement && el.type === 'range' && getComputedStyle(el).appearance === 'none';
    if (!file && !dated && !range && !el.matches(':placeholder-shown')) continue;
    const rect = el.getBoundingClientRect();
    if (!hasArea(rect) || rect.bottom < 0 || rect.top > window.innerHeight) continue;
    if (range) {
      sliders ??= partRules();
      const own = getComputedStyle(el);
      for (const pseudo of RANGE_PARTS) {
        let css = '';
        for (const rule of sliders) {
          if (rule.pseudo !== pseudo) continue;
          const applies = rule.hosts.some((host) => {
            try {
              return el.matches(host);
            } catch {
              return false;
            }
          });
          if (applies) css += rule.css;
        }
        css = withVariables(css, (name) => own.getPropertyValue(name));
        if (css) out.push({ el, pseudo, css, families: [] });
      }
      continue;
    }
    if (dated) {
      const short = zoomShortfall(el, zoom);
      // The part's own width is its content's, so the padding is added to it.
      if (short > 0) {
        out.push({ el, pseudo: '::-webkit-datetime-edit', css: `padding-inline-end:${short}px;`, families: [] });
      }
      continue;
    }
    const pseudo = file ? '::file-selector-button' : '::placeholder';
    const part = getComputedStyle(el, pseudo);
    let css = '';
    for (const prop of file ? FILE_BUTTON_STYLE : PLACEHOLDER_STYLE) {
      const value = part.getPropertyValue(prop);
      // An image by address could not be loaded inside the picture.
      if (value && !value.includes('url(')) css += `${prop}:${value};`;
    }
    out.push({ el, pseudo, css, families: fontFamilyNames(part.fontFamily) });
  }
  return out;
}

/**
 * The boxes in or near the window whose first letter the page styles apart (a drop capital), or whose first line (a
 * lede in small capitals), with that style. The library clones `::before` and `::after` only, so without this a
 * floated initial is set as plain text and its paragraph wraps differently. Where no rule applies the pseudo-element
 * reports its box's own style, which is how a selector that matches under a media query that does not hold is told
 * apart.
 */
function firstLetters(): FirstLetter[] {
  // A box this far outside the window does not reach into it with a floated initial.
  const reach = window.innerHeight;
  const hosts = new Map<string, FirstHost>();
  for (const sheet of [...document.styleSheets, ...(document.adoptedStyleSheets ?? [])]) {
    let rules: CSSRuleList;
    try {
      rules = sheet.cssRules;
    } catch {
      continue;
    }
    let known = firstLetterSheets.get(sheet);
    if (!known || known.rules !== rules.length) {
      known = { rules: rules.length, hosts: [] };
      collectFirstLetterHosts(rules, '', known.hosts);
      firstLetterSheets.set(sheet, known);
    }
    for (const host of known.hosts) hosts.set(host.join(''), host);
  }
  const out: FirstLetter[] = [];
  const seen = { '::first-letter': new Set<Element>(), '::first-line': new Set<Element>() };
  for (const [host, pseudo] of hosts.values()) {
    let found: NodeListOf<Element>;
    try {
      found = document.body.querySelectorAll(host);
    } catch {
      continue;
    }
    const styled = FIRST_STYLE[pseudo];
    for (const el of found) {
      if (seen[pseudo].has(el)) continue;
      seen[pseudo].add(el);
      const rect = el.getBoundingClientRect();
      if (rect.bottom < -reach || rect.top > window.innerHeight + reach) continue;
      if (out.length >= CAPTURE_MAX_FIRST_LETTERS) return out;
      const own = getComputedStyle(el);
      const letter = getComputedStyle(el, pseudo);
      if (!styled.some((prop) => letter.getPropertyValue(prop) !== own.getPropertyValue(prop))) continue;
      let css = '';
      for (const prop of styled) {
        const value = letter.getPropertyValue(prop);
        if (value) css += `${prop}:${value};`;
      }
      const fill = '-webkit-text-fill-color';
      out.push({
        el,
        pseudo,
        css,
        families: fontFamilyNames(letter.fontFamily),
        fillFollowsColor: own.getPropertyValue(fill) === own.color && letter.getPropertyValue(fill) === letter.color,
      });
    }
  }
  return out;
}

/** Step 1. Null when the page has too many elements or layers to capture. */
function discover(square: Square): Discovery | null {
  const all = document.body.querySelectorAll('*');
  if (all.length > CAPTURE_MAX_SCAN) return null;

  const fixedCands: Layer[] = [];
  const stickyCands: Layer[] = [];
  const canvasCands: HTMLCanvasElement[] = [];
  all.forEach((el, order) => {
    if (el.hasAttribute(OVERLAY_ATTR)) return;
    const style = getComputedStyle(el);
    const pos = style.position;
    const isCanvas = el instanceof HTMLCanvasElement;
    if (pos !== 'fixed' && pos !== 'sticky' && !(isCanvas && pos === 'absolute')) return;
    const rect = el.getBoundingClientRect();
    if (!hasArea(rect)) return;
    // A fixed box that is out of the square may still hang a generated box into it: the rule under a header that
    // has slid away.
    const shows =
      intersects(rect, square) ||
      (pos === 'fixed' && generatedRects(el, rect, style).some((box) => intersects(box, square)));
    if (!shows || !isVisible(el)) return;
    if (isCanvas && pos !== 'sticky') canvasCands.push(el);
    if (pos === 'absolute') return;
    const layer: Layer = {
      el,
      fixed: pos === 'fixed',
      z: zIndexOf(style),
      order,
      canvas: isCanvas,
      covers: isCover({
        canvas: isCanvas,
        containsSquare: containsSquare(rect, square),
        opacity: Number.parseFloat(style.opacity),
        backgroundAlpha: alphaOf(style.backgroundColor),
      }),
      under: false,
      plates: [],
    };
    (layer.fixed ? fixedCands : stickyCands).push(layer);
  });

  const fixed: Layer[] = [];
  for (const c of fixedCands) if (!fixed.some((f) => f.el.contains(c.el))) fixed.push(c);
  if (fixed.length > CAPTURE_MAX_LAYERS) return null;

  const stickyAll: Layer[] = [];
  for (const c of stickyCands) {
    if (![...fixed, ...stickyAll].some((l) => l.el.contains(c.el))) stickyAll.push(c);
  }
  const layers = [...fixed, ...stickyBudget(fixed.length, stickyAll, CAPTURE_MAX_LAYERS)];

  const layerEls = new Set(layers.map((l) => l.el));
  const plates: Discovery['plates'] = [];
  for (const canvas of canvasCands) {
    if (layerEls.has(canvas)) continue;
    // Later in document order means deeper, for layers that contain one another.
    const owner = layers.filter((l) => l.el.contains(canvas)).sort((a, b) => b.order - a.order)[0] ?? null;
    // A plate's ancestors are drawn as flat rectangles, which would lose a picture or a gradient behind it, and a
    // plate is drawn before everything else in its group. Under a painted ancestor, or over something painted
    // earlier, the canvas stays an ordinary element and is cloned where it is.
    const root = owner?.el ?? document.body;
    if (hasPaintedAncestor(canvas, root) || hasEarlierPaint(canvas, root, layerEls)) continue;
    owner?.plates.push(canvas);
    plates.push({ canvas, layer: owner });
  }
  return { layers, plates };
}

const FLOW_CONTAINERS = new Set(['block', 'flow-root', 'list-item', 'inline-block', 'table-cell']);
const BLOCK_LEVEL = new Set(['block', 'flex', 'grid', 'flow-root', 'list-item', 'table']);

const px = (v: string) => Number.parseFloat(v) || 0;

/** `keepsScale` for a computed style. */
const drawnAtLaidOutSize = (s: CSSStyleDeclaration) =>
  keepsScale({
    transform: s.transform,
    rotate: s.rotate ?? '',
    scale: s.scale ?? '',
    zoom: s.getPropertyValue('zoom'),
  });

/** Whether the block children of this element are laid out as plain block flow, top to bottom. */
const isFlowContainer = (el: Element, s: CSSStyleDeclaration) =>
  FLOW_CONTAINERS.has(s.display) &&
  s.writingMode === 'horizontal-tb' &&
  s.columnCount === 'auto' &&
  el.tagName !== 'FIELDSET' &&
  el.tagName !== 'DETAILS';

/** A line of text or an inline box, and a box that is not where the flow put it: the measured edge is lost at both. */
const LINE: FlowChild = { kind: 'inline', still: false, top: 0, bottom: 0, marginTop: 0, marginBottom: 0 };
const ADRIFT: FlowChild = { kind: 'block', still: false, top: 0, bottom: 0, marginTop: 0, marginBottom: 0 };

function flowChild(s: CSSStyleDeclaration, rect: DOMRect): FlowChild {
  const base = {
    still: false,
    top: rect.top,
    bottom: rect.bottom,
    marginTop: px(s.marginTop),
    marginBottom: px(s.marginBottom),
  };
  if (s.display === 'contents' || s.cssFloat !== 'none') return { ...base, kind: 'stop' };
  if (s.position === 'absolute' || s.position === 'fixed') return { ...base, kind: 'out' };
  if (!BLOCK_LEVEL.has(s.display)) return { ...base, kind: 'inline' };
  const inPlace = s.position === 'static' || (s.position === 'relative' && px(s.top) === 0 && px(s.bottom) === 0);
  // A box that is only moved (a scrubbed track, a parallax) keeps its place in the flow: its edges are measured
  // from where it would be without the move.
  const moved =
    inPlace && s.clear === 'none'
      ? movedBy({ transform: s.transform, translate: s.translate ?? '', rotate: s.rotate ?? '', scale: s.scale ?? '' })
      : null;
  if (!moved) return { ...base, kind: 'block' };
  return { ...base, kind: 'block', still: true, top: rect.top - moved.y, bottom: rect.bottom - moved.y };
}

/** Whether the element generates a `::before` box that takes space in its flow. */
function hasFlowBefore(el: Element): boolean {
  const s = getComputedStyle(el, '::before');
  return (
    s.content !== 'none' &&
    s.content !== 'normal' &&
    s.display !== 'none' &&
    s.position !== 'absolute' &&
    s.position !== 'fixed'
  );
}

const IMAGE_PROPERTIES = [
  'background-image',
  'border-image-source',
  '-webkit-border-image',
  '-webkit-mask-image',
  'list-style-image',
];
/** The properties of a generated box whose images the capture embeds itself (see embedCssImages). */
const GENERATED_IMAGE_PROPERTIES = [...IMAGE_PROPERTIES, 'mask-image', 'content'];
const MARGIN_SIDES = ['top', 'right', 'bottom', 'left'];
const LOGICAL_MARGINS = ['margin-inline-start', 'margin-inline-end', 'margin-block-start', 'margin-block-end'];

/**
 * The sides of a box whose margin is `auto`. The style the library copies holds the margin in pixels, and the
 * browser gives `0px` for an `auto` one on a flex or grid item and, at times, on a plain block too (a column centred
 * with `margin-inline: auto` sat at the left edge in the clone). The typed style still says `auto`, and `auto` in the
 * clone resolves as it did on the page.
 */
function autoMargins(el: Element): string {
  const map = el.computedStyleMap?.();
  if (!map) return '';
  return MARGIN_SIDES.filter((side) => String(map.get(`margin-${side}`)) === 'auto').join(' ');
}

/**
 * The perspective a box is drawn under: its parent's, or the one that reaches it through parents that keep their
 * children in 3D. Zero for none.
 */
function perspectiveOver(el: Element, parentStyle: CSSStyleDeclaration | null): number {
  let style = parentStyle;
  for (let p = el.parentElement; p && style; p = p.parentElement, style = p ? getComputedStyle(p) : null) {
    const distance = px(style.perspective);
    if (distance) return distance;
    if (style.transformStyle !== 'preserve-3d') break;
  }
  return 0;
}

/**
 * What the capture does with a box whose 3D transform takes it behind the viewer under the perspective it is drawn
 * with (a ceiling tilted over the reader's head): null for a box that stays in front, the part in front and the
 * box's size (for planeAsPicture) where a straight cut leaves that part, and false for a box the capture cannot draw.
 * A picture of the page is only sure to draw what stays in front of the eye. The box's own transform is what is
 * measured; one a 3D parent adds is not.
 */
function frontPart(
  el: Element,
  style: CSSStyleDeclaration,
  parentStyle: CSSStyleDeclaration | null,
): string | false | null {
  if (!style.transform.startsWith('matrix3d(') || !(el instanceof HTMLElement)) return null;
  const size = { width: el.offsetWidth, height: el.offsetHeight };
  if (size.width <= 0 || size.height <= 0) return null;
  const [x, y, z] = style.transformOrigin.split(' ').map(px);
  const m = new DOMMatrixReadOnly(style.transform);
  const origin = { x: x ?? 0, y: y ?? 0, z: z ?? 0 };
  const perspective = perspectiveOver(el, parentStyle) || null;
  if (!reachesBehindViewer(m, origin, size, perspective)) return null;
  // Children kept in 3D each have a depth of their own, and a picture of the box would flatten them.
  if (style.transformStyle === 'preserve-3d') return false;
  // A picture, a canvas or a field has no content to lay flat: what it shows is not its children.
  if (REPLACED_TAGS.has(el.tagName)) return false;
  const part = partInFront(m, origin, size, perspective);
  return part ? `${part.x} ${part.y} ${part.width} ${part.height} ${size.width} ${size.height}` : false;
}

/** How many fonts one capture measures; boxes in a font past these are copied as they are. */
const FONT_MODE_PROBES = 64;
/** How many web families at the head of a family list one font is measured without. */
const FONT_LEADING_FAMILIES = 3;
const FONT_MODE_TEXT = 'Sphinx of black quartz, judge my vow 0123456789';
const FONT_PROPERTIES = [
  'font-family',
  'font-size',
  'font-style',
  'font-weight',
  'font-stretch',
  'font-variation-settings',
  'font-optical-sizing',
  'font-feature-settings',
  'font-kerning',
  'font-synthesis',
  'font-size-adjust',
  '-webkit-locale',
  // Part of the key: the browser keeps a font for each text mode, and the modes of one family can stand a pixel apart
  // (one made while the page loaded keeps the ascent of a screen with one pixel to the CSS pixel).
  'text-rendering',
] as const;
/** Boxes that lay out no child of their own, or lay one out in a part of a table. */
const NO_PROBE_TAGS = new Set([
  ...REPLACED_TAGS,
  'HTML',
  'BR',
  'HR',
  'WBR',
  'TABLE',
  'THEAD',
  'TBODY',
  'TFOOT',
  'TR',
  'COLGROUP',
  'COL',
  'OPTION',
  'OPTGROUP',
  'DATALIST',
  'METER',
  'PROGRESS',
]);

interface FontProbe {
  key: string;
  values: string[];
  /** A box of the page set in this font, where one can hold the lines that measure it. */
  host: HTMLElement | null;
}

const probeHost = (el: Element): HTMLElement | null =>
  el instanceof HTMLElement && !el.shadowRoot && !NO_PROBE_TAGS.has(el.tagName) ? el : null;

function fontProbe(el: Element, style: CSSStyleDeclaration): FontProbe {
  const values = FONT_PROPERTIES.map((prop) => style.getPropertyValue(prop));
  return { key: values.join('|'), values, host: probeHost(el) };
}

/** What a capture learns of one font of the page. */
interface FontFinding {
  /** `text-rendering: geometricPrecision` leaves a line of its text where it is on the page (see renderingMarks). */
  unmoved: boolean;
  /** The family list without the web families at its head that the page does not draw this text in, or null. */
  family: string | null;
}

/** Each web family of the page, in lower case, with the ranges of its loaded faces. */
function webFamilies(): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const face of document.fonts) {
    const name = fontFamilyNames(face.family)[0];
    if (!name) continue;
    const ranges = out.get(name) ?? [];
    if (face.status === 'loaded') ranges.push(face.unicodeRange);
    out.set(name, ranges);
  }
  return out;
}

const PROBE_BOX =
  'all:unset;display:block;position:absolute;left:0;top:0;width:0;height:0;overflow:hidden;visibility:hidden;pointer-events:none;white-space:nowrap;line-height:normal;text-indent:0;text-transform:none';
// Every line starts at the same point, so that a box that projects its content sizes them alike.
const PROBE_LINE = 'all:unset;display:block;position:absolute;left:0;top:0';
const PROBE_BASELINE = 'all:unset;display:inline-block;width:0;height:0;vertical-align:baseline';

/**
 * Measures each font where the page draws it. The browser resolves a family list once for each set of font
 * properties and keeps the answer: text laid out before a web font arrived (`font-display: optional`) stays in the
 * next family after the font has loaded, while a box styled afresh gets the font. It also keeps a font's metrics from
 * when it was made. So the lines are laid out inside a box set in the font, where they inherit what its text has,
 * and compared with the same line in the precise text mode and without the web families at the head of the list.
 * `modes` is false where the copy is laid out as the page is and only the families are in question.
 */
function fontFindings(fonts: ReadonlyMap<string, FontProbe>, modes: boolean): Map<string, FontFinding> {
  const out = new Map<string, FontFinding>();
  const web = webFamilies();
  if (fonts.size === 0 || (!modes && web.size === 0)) return out;
  let seen: Set<number> | null = null;
  const detached = document.createElement('div');
  detached.setAttribute('aria-hidden', 'true');
  detached.style.cssText = 'position:absolute;left:-9999px;top:0;visibility:hidden;pointer-events:none';
  const line = (box: HTMLElement, text: string, family: string | null, precise: boolean) => {
    const el = document.createElement('mjify-line');
    el.style.cssText = PROBE_LINE;
    if (family !== null) el.style.fontFamily = family;
    if (precise) el.style.textRendering = 'geometricPrecision';
    const baseline = document.createElement('mjify-mark');
    baseline.style.cssText = PROBE_BASELINE;
    const span = document.createElement('mjify-text');
    span.style.cssText = 'all:unset';
    span.textContent = text;
    el.append(baseline, span);
    box.append(el);
    return { baseline, text: span };
  };
  const probes = [];
  for (const font of fonts.values()) {
    const names = familyList(font.values[0]!);
    const lead = leadingWebFamilies(names, web, FONT_LEADING_FAMILIES);
    if (!modes && lead === 0) continue;
    let text = FONT_MODE_TEXT;
    if (lead > 0) {
      // The page's own characters of the families in question: a family for one script has no glyph of the sample.
      seen ??= pageCodePoints();
      for (const name of names.slice(0, lead)) {
        for (const range of (web.get(fontFamilyNames(name)[0]!) ?? []).slice(0, FONT_LEADING_FAMILIES)) {
          text += probeText(range, '', seen);
        }
      }
    }
    const box = document.createElement('mjify-probe');
    box.setAttribute('aria-hidden', 'true');
    box.style.cssText = PROBE_BOX;
    if (!font.host) FONT_PROPERTIES.forEach((prop, i) => box.style.setProperty(prop, font.values[i]!));
    const lists = [null, ...Array.from({ length: lead }, (_, j) => names.slice(j + 1).join(', '))];
    probes.push({
      key: font.key,
      box,
      lists,
      plain: lists.map((list) => line(box, text, list, false)),
      precise: modes ? lists.map((list) => line(box, text, list, true)) : null,
    });
    (font.host ?? detached).append(box);
  }
  if (probes.length === 0) return out;
  if (detached.childNodes.length > 0) document.body.append(detached);
  const measure = (l: { baseline: Element; text: Element }) => {
    const text = l.text.getBoundingClientRect();
    return [text.width, text.height, l.baseline.getBoundingClientRect().top - text.top];
  };
  const same = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]!) < 0.01);
  const measured = probes.map((probe) => ({
    probe,
    plain: probe.plain.map(measure),
    precise: probe.precise?.map(measure) ?? null,
  }));
  for (const { probe } of measured) probe.box.remove();
  detached.remove();
  for (const { probe, plain, precise } of measured) {
    const page = plain[0]!;
    // A box that lays out nothing (hidden content) says nothing of its font.
    if (!(page[0]! > 0 && page[1]! > 0)) continue;
    const cut = familiesNotDrawn(plain.slice(1).map((without) => same(without, page)));
    out.set(probe.key, {
      unmoved: precise !== null && same(precise[cut]!, page),
      family: cut > 0 ? probe.lists[cut]! : null,
    });
  }
  return out;
}

/**
 * The zoom the page is laid out at: the device pixel ratio where the browser lays out in device pixels, so that a
 * box can end on half a CSS pixel on a screen with two pixels to each; 1 where it lays out in CSS pixels and only
 * paints finer.
 */
function layoutZoom(): number {
  const ratio = window.devicePixelRatio || 1;
  if (ratio === 1) return 1;
  const host = document.createElement('div');
  host.setAttribute('aria-hidden', 'true');
  host.style.cssText = 'position:absolute;left:-9999px;top:0;width:8px;visibility:hidden;pointer-events:none';
  const boxes = GRID_PROBE_SIZES.map((size) => {
    const box = document.createElement('div');
    box.style.height = `${size}px`;
    host.append(box);
    return box;
  });
  document.body.append(host);
  const sizes = boxes.map((box) => box.getBoundingClientRect().height);
  host.remove();
  return laidOutInDevicePixels(sizes, ratio) ? ratio : 1;
}

/**
 * A line height written as a number is laid out as numberLineHeightUnits has it, and the copy carries it in pixels,
 * which are rounded to the nearest unit instead: where the two differ each line of the copy is a unit off and
 * everything under enough lines a pixel. Returns the height to write, a quarter of a unit above the line's own so
 * that it is read back as that.
 */
function lineHeightAsLaidOut(el: Element, style: CSSStyleDeclaration, grid: number): number | null {
  const height = px(style.lineHeight);
  const size = px(style.fontSize);
  if (!(height > 0) || !(size > 0)) return null;
  const written = Math.round(height * grid);
  // The number as the computed sizes have it, to six digits: only a line near a step needs the number itself.
  const near = (height / size) * Math.round(size * grid);
  if (Math.floor(near - 0.1) === written && Math.floor(near + 0.1) === written) return null;
  const set = el.computedStyleMap?.().get('line-height');
  if (!(set instanceof CSSUnitValue) || set.unit !== 'number') return null;
  const units = numberLineHeightUnits(set.value, size, grid);
  return units === written ? null : (units + 0.25) / grid;
}

const BORDER_WIDTHS = [
  'border-top-width',
  'border-right-width',
  'border-bottom-width',
  'border-left-width',
  'outline-width',
  'column-rule-width',
];
const TURNING = ['transform', 'translate', 'rotate', 'scale'];

/**
 * A box with a transform animation gets a layer of its own even while the animation leaves it alone (a row that
 * tilts only near the fold), and the browser starts that layer on a whole pixel: what is inside keeps its place
 * from that corner, not from the page. Returns how far each such box is drawn from where the layout puts it.
 */
function originSnaps(): Map<Element, { x: number; y: number }> {
  const found = new Set<Element>();
  for (const animation of document.getAnimations()) {
    const effect = animation.effect;
    if (!(effect instanceof KeyframeEffect) || !effect.target || effect.pseudoElement) continue;
    if (effect.getKeyframes().some((frame) => TURNING.some((prop) => prop in frame))) found.add(effect.target);
  }
  const ordered = [...found].sort((a, b) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));
  const snaps = new Map<Element, { x: number; y: number }>();
  const grid = window.devicePixelRatio || 1;
  next: for (const el of ordered) {
    if (!stillTransform(getComputedStyle(el))) continue;
    let x = 0;
    let y = 0;
    for (let at = el.parentElement; at; at = at.parentElement) {
      const above = snaps.get(at);
      if (above) {
        x += above.x;
        y += above.y;
      } else if (!stillTransform(getComputedStyle(at))) continue next;
    }
    const rect = el.getBoundingClientRect();
    const left = rect.left + x;
    const top = rect.top + y;
    snaps.set(el, { x: Math.round(left * grid) / grid - left, y: Math.round(top * grid) / grid - top });
  }
  return snaps;
}

const ROW_DISPLAYS = new Set(['table-row', 'table-row-group', 'table-header-group', 'table-footer-group']);

/**
 * In a table with collapsed borders a row shares a border with the row beside it, and half of it lies in each.
 * Emptied, a row out of the square would take its half from the first row in the square, whose content would
 * rise. True for a row or a group of rows out of the square beside one that is not: its cells are then emptied one
 * by one, and each keeps its borders.
 */
function sharesBorders(el: Element, style: CSSStyleDeclaration, square: Square): boolean {
  if (style.borderCollapse !== 'collapse' || !ROW_DISPLAYS.has(style.display)) return false;
  type Step = 'previousElementSibling' | 'nextElementSibling';
  // The box laid out next to one: a row that is not shown (a filtered one) shares nothing.
  const shown = (from: Element, step: Step): Element | null => {
    for (let at = from[step]; at; at = at[step]) if (getComputedStyle(at).display !== 'none') return at;
    return null;
  };
  const group =
    el.parentElement && ROW_DISPLAYS.has(getComputedStyle(el.parentElement).display) ? el.parentElement : null;
  return (['previousElementSibling', 'nextElementSibling'] as const).some((step) => {
    const row = shown(el, step) ?? (group && shown(group, step));
    return !!row && ROW_DISPLAYS.has(getComputedStyle(row).display) && intersects(row.getBoundingClientRect(), square);
  });
}

/**
 * The height an emptied group of rows of a table with collapsed borders needs to reach the next group. A wide border
 * between two groups can lie partly outside both boxes (the ledger's head had a 2 px rule under it, and its body
 * started 1 px under the head's box); emptied, the group has no cells to draw it with, and the groups under it would
 * rise by that much. Null when the next group starts where the box ends.
 */
function rowGroupReach(el: Element, rect: DOMRect, style: CSSStyleDeclaration): string | null {
  const grouping = (display: string) => ROW_DISPLAYS.has(display) && display !== 'table-row';
  // A footer group is laid out last, wherever it stands.
  if (style.borderCollapse !== 'collapse' || !grouping(style.display) || style.display === 'table-footer-group') {
    return null;
  }
  for (let at = el.nextElementSibling; at; at = at.nextElementSibling) {
    const display = getComputedStyle(at).display;
    if (!grouping(display) || display === 'table-footer-group') continue;
    const reach = at.getBoundingClientRect().top - rect.top;
    return reach - rect.height > 0.01 ? `${reach}px` : null;
  }
  return null;
}

/**
 * A pruned block whose `::after` would, in the copy, be its first content: on the page its text or children come
 * first, and the generated box's top margin stays inside it; emptied, that margin collapses through the box's top and
 * moves it and everything after it down (a heading's rule, `margin-block-start: 0.9rem`, under a label).
 */
function opened(el: Element, style: CSSStyleDeclaration): boolean {
  if ((style.display !== 'block' && style.display !== 'list-item') || !el.hasChildNodes() || hasFlowBefore(el)) {
    return false;
  }
  if (px(style.paddingTop) || px(style.borderTopWidth)) return false;
  const after = getComputedStyle(el, '::after');
  return (
    after.content !== 'none' &&
    after.content !== 'normal' &&
    !after.display.startsWith('inline') &&
    (after.position === 'static' || after.position === 'relative') &&
    after.cssFloat === 'none' &&
    px(after.marginTop) !== 0
  );
}

/**
 * Whether a box's transforms leave it where its offsets put it: none, or what an animation that ends where it began
 * leaves (`scale: 1`).
 */
function stillTransform(style: CSSStyleDeclaration): boolean {
  const zero = (v: string) => v.split(' ').every((part) => Number.parseFloat(part) === 0);
  return (
    (style.transform === 'none' || new DOMMatrixReadOnly(style.transform).isIdentity) &&
    (style.translate === 'none' || zero(style.translate)) &&
    (style.scale === 'none' || style.scale.split(' ').every((part) => Number.parseFloat(part) === 1)) &&
    (style.rotate === 'none' || zero(style.rotate.split(' ').at(-1) ?? ''))
  );
}

/**
 * A box that scrolls, on a page whose scrollbars take no room in it: they overlay the content (a phone, a touch screen,
 * an overlay setting) or the page hides them. The copy is drawn as a picture, which gives every scrolling box a
 * scrollbar that takes room: a strip of cards aligned to its bottom would rise by the scrollbar's height.
 */
function barless(el: Element, style: CSSStyleDeclaration): boolean {
  const scrolls = (v: string) => v === 'auto' || v === 'scroll';
  if (!(el instanceof HTMLElement) || !(scrolls(style.overflowX) || scrolls(style.overflowY))) return false;
  const across = el.offsetWidth - el.clientWidth - px(style.borderLeftWidth) - px(style.borderRightWidth);
  const down = el.offsetHeight - el.clientHeight - px(style.borderTopWidth) - px(style.borderBottomWidth);
  return across < 1 && down < 1;
}

/**
 * True when the element, or a box it sits in, is moved, turned or sized by a transform. One that changes nothing
 * (a script's `translate(0px, 0px)` on a box it pins) does not count: the browser lays such a box out where it is.
 */
function carried(el: Element): boolean {
  for (let at: Element | null = el; at; at = at.parentElement) {
    if (!stillTransform(getComputedStyle(at))) return true;
  }
  return false;
}

/** A box's own turn: its `rotate`, `scale` and `transform`, in the order the browser applies them. */
function turnOf(s: CSSStyleDeclaration): DOMMatrix {
  let m = new DOMMatrix();
  const turn = rotateOf(s.rotate);
  if (turn) m = m.rotateAxisAngle(turn.x, turn.y, turn.z, turn.degrees);
  const factor = scaleOf(s.scale);
  if (factor) m = m.scale(factor.x, factor.y, factor.z);
  return s.transform === 'none' ? m : m.multiply(new DOMMatrixReadOnly(s.transform));
}

const turns = (s: CSSStyleDeclaration) =>
  s.transform !== 'none' || rotateOf(s.rotate) !== null || scaleOf(s.scale) !== null;

/**
 * Whether a box with `backface-visibility: hidden` is turned away from the viewer (the back of a flip card), where
 * the page does not paint it and a picture of the page would. Its own turn is joined to those of the parents that
 * keep it in 3D.
 */
function turnedAway(el: Element, style: CSSStyleDeclaration, parentStyle: CSSStyleDeclaration): boolean {
  if (style.backfaceVisibility !== 'hidden') return false;
  if (!turns(style) && parentStyle.transformStyle !== 'preserve-3d') return false;
  let m = turnOf(style);
  let over: CSSStyleDeclaration | null = parentStyle;
  for (let p = el.parentElement; p && over?.transformStyle === 'preserve-3d';) {
    m = turnOf(over).multiply(m);
    p = p.parentElement;
    over = p ? getComputedStyle(p) : null;
  }
  return showsBack(m);
}

/** The boxes one capture has looked through for one that reaches into the square, and what it found under each. */
interface ReachSearch {
  boxes: number;
  known: Map<Element, boolean>;
}

/**
 * Whether a box outside the square holds one that is in it, however far down: a pinned figure that a script moves
 * out of its spacer, a badge that hangs off its card, a generated box that a box carries into the square. A box
 * that clips its content shows nothing outside itself.
 * Null where the page has more boxes than one capture looks through, and the capture declines.
 */
function childReaches(el: Element, style: CSSStyleDeclaration, square: Square, search: ReachSearch): boolean | null {
  const known = search.known.get(el);
  if (known !== undefined) return known;
  let found: boolean | null = false;
  // A box that clips one way only (`overflow-x: clip` on a page's shell) still shows what hangs out of it the other
  // way, in the part of the square that lies along it.
  const clipsX = style.overflowX !== 'visible';
  const clipsY = style.overflowY !== 'visible';
  let open = !clipsX && !clipsY;
  if (clipsX !== clipsY) {
    const r = el.getBoundingClientRect();
    open = clipsX
      ? r.left < square.left + square.size && r.right > square.left
      : r.top < square.top + square.size && r.bottom > square.top;
  }
  if (open) {
    for (const child of el.children) {
      if (++search.boxes > CAPTURE_MAX_REACH) return null;
      const rect = child.getBoundingClientRect();
      if (hasArea(rect) && intersects(rect, square)) found = true;
      else {
        const inner = getComputedStyle(child);
        if (inner.display === 'none') continue;
        if (generatedRects(child, rect, inner).some((box) => intersects(box, square))) found = true;
        else if (child.childElementCount > 0) found = childReaches(child, inner, square, search);
      }
      if (found !== false) break;
    }
  }
  if (found !== null) search.known.set(el, found);
  return found;
}

/**
 * Step 4: what to clone in one group, and whether the page is within budget. `count.n` is shared by every group.
 * `base` also leaves out fixed layers and hides sticky ones. Boxes that take part in baseline alignment are cloned
 * whole, since emptying them moves their neighbors. It also records the margins to pin on the clones.
 */
function walkGroup(
  root: Element,
  base: boolean,
  square: Square,
  disc: Discovery,
  count: { n: number; reach: ReachSearch; fonts: Map<string, FontProbe> | null },
  grid: number,
): GroupWalk | null {
  const walk: GroupWalk = {
    omit: new Set(),
    pruned: new Set(),
    hide: [],
    pins: new Map(),
    autos: new Map(),
    planes: new Map(),
    ink: { top: 0, right: 0, bottom: 0, left: 0 },
    leads: new Map(),
    texts: [],
    sizes: new Map(),
    holds: new Map(),
    bare: new Set(),
    sealed: new Set(),
    shifts: new Map(),
  };
  const placeOf = new Map<Element, number>();
  const noteText = (el: Element, style: CSSStyleDeclaration) => {
    if (!count.fonts) return;
    const font = fontProbe(el, style);
    const known = count.fonts.get(font.key);
    if (known) known.host ??= font.host;
    else if (count.fonts.size < FONT_MODE_PROBES) count.fonts.set(font.key, font);
    placeOf.set(el, walk.texts.length);
    const parent = el.parentElement ? (placeOf.get(el.parentElement) ?? -1) : -1;
    walk.texts.push({ el, parent, rendering: style.textRendering.toLowerCase(), font: font.key });
  };
  const noteLead = (el: Element, style: CSSStyleDeclaration) => {
    const lead = lineHeightAsLaidOut(el, style, grid);
    if (lead !== null) walk.leads.set(el, lead);
  };
  // A long box's computed size is reported more coarsely than it is laid out, and each box after it would sit a step
  // of the layout higher in the copy: enough to move an edge that lies near the middle of a pixel.
  const noteSize = (el: Element, rect: DOMRect, style: CSSStyleDeclaration) => {
    if ((rect.width < 1000 && rect.height < 1000) || !drawnAtLaidOutSize(style)) return;
    const inner = style.boxSizing !== 'border-box';
    const edges = (a: string, b: string, c: string, d: string) => (inner ? px(a) + px(b) + px(c) + px(d) : 0);
    const across = edges(style.paddingLeft, style.paddingRight, style.borderLeftWidth, style.borderRightWidth);
    const down = edges(style.paddingTop, style.paddingBottom, style.borderTopWidth, style.borderBottomWidth);
    const width = measuredPx(style.width, rect.width - across, grid);
    const height = measuredPx(style.height, rect.height - down, grid);
    if (width || height) walk.sizes.set(el, `${width ?? ''},${height ?? ''}`);
  };
  // An offset of a thousand pixels is reported as coarsely as a size is. A box held from both sides is placed as well
  // by the nearer one alone, which is reported finely: unless the page set both and the size, and ignores that one.
  // An offset on the grid that its six digits round down reads back a step short at any length, and is given as the
  // box is placed (see measuredOffset).
  const noteHold = (el: Element, rect: DOMRect, style: CSSStyleDeclaration) => {
    if (style.position !== 'absolute') return;
    // The box it is placed in: the nearest that is placed itself. A wrong guess fails the sums below. The group's own
    // box is not placed in its picture, where its clone has the picture's size and not its own.
    let within = el.parentElement;
    while (within && within !== root && getComputedStyle(within).position === 'static') within = within.parentElement;
    if (!within || within === root) return;
    const room = { box: within.getBoundingClientRect(), style: getComputedStyle(within) };
    const loose: string[] = [];
    const sum = (of: CSSStyleDeclaration, ...props: string[]) =>
      props.reduce((total, prop) => total + px(of.getPropertyValue(prop)), 0);
    for (const [a, b, before, after, size, start, end] of HOLDS) {
      const keep = nearSide(style.getPropertyValue(a), style.getPropertyValue(b), grid);
      if (keep === null) continue;
      const inner = style.boxSizing !== 'border-box';
      const own = inner ? sum(style, start, end, `padding-${a}`, `padding-${b}`) : 0;
      const taken = sum(style, a, b, before, after, size) + own;
      if (Math.abs(room.box[size] - sum(room.style, start, end) - taken) <= 0.06) loose.push(keep === 0 ? b : a);
    }
    // Where a transform moves the box, its rectangle is not where its offsets put it.
    const moved = !stillTransform(style);
    if (!moved) {
      for (const [side, edge, margin, border] of [
        ['left', 'left', 'margin-left', 'border-left-width'],
        ['top', 'top', 'margin-top', 'border-top-width'],
      ] as const) {
        if (loose.includes(side)) continue;
        const measured =
          rect[edge] - room.box[edge] - px(room.style.getPropertyValue(border)) - px(style.getPropertyValue(margin));
        const exact = measuredOffset(style.getPropertyValue(side), measured, grid);
        if (exact) loose.push(`${side}=${exact}`);
      }
    }
    if (loose.length) walk.holds.set(el, loose.join(' '));
  };
  noteLead(root, getComputedStyle(root));
  noteText(root, getComputedStyle(root));
  // A layer's picture is its own box, so what it draws outside that box needs room around it. The base is the page.
  const frame = base ? null : root.getBoundingClientRect();
  const drawn = frame && { top: frame.top, right: frame.right, bottom: frame.bottom, left: frame.left };
  const noteInk = (el: Element, rect: DOMRect, style: CSSStyleDeclaration) => {
    if (!drawn || !hasArea(rect)) return;
    const shadow = shadowReach(style.boxShadow);
    const outline = style.outlineStyle === 'none' ? 0 : Math.max(0, px(style.outlineWidth) + px(style.outlineOffset));
    drawn.top = Math.min(drawn.top, rect.top - Math.max(shadow.top, outline));
    drawn.right = Math.max(drawn.right, rect.right + Math.max(shadow.right, outline));
    drawn.bottom = Math.max(drawn.bottom, rect.bottom + Math.max(shadow.bottom, outline));
    drawn.left = Math.min(drawn.left, rect.left - Math.max(shadow.left, outline));
    for (const box of generatedRects(el, rect, style)) {
      drawn.top = Math.min(drawn.top, box.top);
      drawn.right = Math.max(drawn.right, box.right);
      drawn.bottom = Math.max(drawn.bottom, box.bottom);
      drawn.left = Math.min(drawn.left, box.left);
    }
  };
  const fixedEls = new Set(disc.layers.filter((l) => l.fixed).map((l) => l.el));
  const stickyEls = new Set(disc.layers.filter((l) => !l.fixed).map((l) => l.el));
  const plateEls = new Set(disc.plates.map((p) => p.canvas));
  if (++count.n > CAPTURE_MAX_NODES) return null;

  // `whole`: inside a box that takes part in baseline alignment or projects its content, where nothing may be emptied.
  // `warped`: inside a box that scales, rotates or zooms its content, where a gap on screen is not a gap in CSS pixels.
  const visit = (parent: Element, parentStyle: CSSStyleDeclaration, whole: boolean, warped: boolean): boolean => {
    const flow: FlowChild[] | null = !warped && isFlowContainer(parent, parentStyle) ? [] : null;
    const flowEls: (Element | null)[] = [];
    const note = (child: FlowChild, el: Element | null) => {
      if (!flow) return;
      flow.push(child);
      flowEls.push(el);
    };
    // A generated box before the first child is a line the walk cannot see.
    if (flow && hasFlowBefore(parent)) note(LINE, null);
    // The library moves the children of a scrolled box by its scroll on the base alone, and only those that are HTML:
    // a plan drawn in an `svg` inside a strip panned sideways would show the strip's start.
    const scrolled = parent.scrollLeft || parent.scrollTop ? `${parent.scrollLeft} ${parent.scrollTop}` : null;
    for (const node of parent.childNodes) {
      if (node.nodeType === 3) {
        if (flow && /\S/.test((node as Text).data)) note(LINE, null);
        continue;
      }
      if (node.nodeType !== 1) continue;
      const el = node as Element;
      const style = getComputedStyle(el);
      if (style.display === 'none' || el.hasAttribute(OVERLAY_ATTR)) {
        walk.omit.add(el);
        continue;
      }
      noteLead(el, style);
      noteText(el, style);
      if (base && fixedEls.has(el)) {
        walk.omit.add(el);
        continue;
      }
      if (plateEls.has(el as HTMLCanvasElement)) {
        walk.omit.add(el);
        continue;
      }
      if (base && stickyEls.has(el)) {
        if (++count.n > CAPTURE_MAX_NODES) return false;
        walk.pruned.add(el);
        walk.hide.push(el);
        // A stuck box is not where the flow put it.
        note(ADRIFT, null);
        continue;
      }
      const autos = autoMargins(el);
      if (autos) walk.autos.set(el, autos);
      if (barless(el, style)) walk.bare.add(el);
      if (scrolled && (!base || !(el instanceof HTMLElement))) walk.shifts.set(el, scrolled);
      const rect = el.getBoundingClientRect();
      if (!warped) {
        noteSize(el, rect, style);
        noteHold(el, rect, style);
      }
      note(flowChild(style, rect), el);
      const keep =
        whole ||
        projects(style) ||
        keepsWhole(
          {
            tag: el.tagName,
            display: style.display,
            alignSelf: style.alignSelf,
            hasChildren: el.childNodes.length > 0,
          },
          { display: parentStyle.display, alignItems: parentStyle.alignItems },
        );
      // A fixed box that is out of the square is placed, in the copy, against the copy's own picture, which the
      // scroll then moves: a banner at the foot of the window would lie across the square. It takes no room.
      if (style.position === 'fixed' && outside(rect, square)) {
        const reaches = childReaches(el, style, square, count.reach);
        if (reaches === null) return false;
        if (!reaches) {
          if (++count.n > CAPTURE_MAX_NODES) return false;
          walk.omit.add(el);
          continue;
        }
      }
      // A stuck box that is out of the square sticks, in the copy, to the edge of the copy's own picture: a bar at
      // the foot of the window would lie across the square.
      const stuckAway = style.position === 'sticky' && outside(rect, square);
      if ((!keep || stuckAway) && outside(rect, square)) {
        const reaches = childReaches(el, style, square, count.reach);
        if (reaches === null) return false;
        if (!reaches) {
          if (++count.n > CAPTURE_MAX_NODES) return false;
          if (stuckAway) walk.hide.push(el);
          if (!keep && !sharesBorders(el, style, square)) {
            walk.pruned.add(el);
            if (opened(el, style)) walk.sealed.add(el);
            const reach = rowGroupReach(el, rect, style);
            if (reach) walk.sizes.set(el, `${walk.sizes.get(el)?.split(',')[0] ?? ''},${reach}`);
            continue;
          }
          if (!visit(el, style, keep, warped || !drawnAtLaidOutSize(style))) return false;
          continue;
        }
      }
      // A picture of the page paints the back of a face the page hides, over the face that shows.
      // A box whose neighbors are placed by what it holds keeps that, unseen.
      const away = turnedAway(el, style, parentStyle);
      if (away) {
        if (++count.n > CAPTURE_MAX_NODES) return false;
        walk.hide.push(el);
        if (!keep) {
          walk.pruned.add(el);
          continue;
        }
        if (!visit(el, style, keep, warped || !drawnAtLaidOutSize(style))) return false;
        continue;
      }
      if (el.tagName === 'IFRAME' && intersects(rect, square) && isVisible(el)) return false;
      if (isVisible(el)) {
        const front = frontPart(el, style, parentStyle);
        if (front === false) return false;
        if (front) walk.planes.set(el, front);
      }
      if (++count.n > CAPTURE_MAX_NODES) return false;
      if (inkShows) noteInk(el, rect, style);
      if (!visit(el, style, keep, warped || !drawnAtLaidOutSize(style))) return false;
    }
    if (flow && flow.length) {
      const box = parent.getBoundingClientRect();
      // A cell's content starts where its alignment puts it, under the half of a collapsed border; and a block
      // that aligns its content has moved it too. Neither offset is a margin.
      const offset = parentStyle.display === 'table-cell' || parentStyle.alignContent !== 'normal';
      const contentTop = offset
        ? null
        : box.top + px(parentStyle.borderTopWidth) + px(parentStyle.paddingTop) - parent.scrollTop;
      for (const p of marginPins(contentTop, flow)) {
        const el = flowEls[p.index];
        if (el) walk.pins.set(el, p);
      }
    }
    return true;
  };
  let warped = false;
  let projected = false;
  let inkShows = false;
  for (let a: Element | null = root; a && !(warped && projected); a = a.parentElement) {
    const style = getComputedStyle(a);
    warped ||= !drawnAtLaidOutSize(style);
    projected ||= projects(style);
  }
  const rootStyle = getComputedStyle(root);
  const over = root.parentElement ? getComputedStyle(root.parentElement) : null;
  // A group's own box is its picture's frame, so one that reaches behind the viewer is not drawn.
  if (isVisible(root) && frontPart(root, rootStyle, over) !== null) return null;
  // A layer that clips its content shows nothing of it outside its box; its own shadow and outline still show.
  inkShows = !base && rootStyle.overflowX === 'visible' && rootStyle.overflowY === 'visible';
  if (frame) noteInk(root, frame, rootStyle);
  if (!visit(root, rootStyle, projected, warped)) return null;
  if (frame && drawn) {
    // Only the part inside the square is ever drawn.
    const room = (past: number, toEdge: number) => Math.ceil(Math.max(0, Math.min(past, toEdge)));
    walk.ink = {
      top: room(frame.top - drawn.top, frame.top - square.top),
      right: room(drawn.right - frame.right, square.left + square.size - frame.right),
      bottom: room(drawn.bottom - frame.bottom, square.top + square.size - frame.bottom),
      left: room(frame.left - drawn.left, frame.left - square.left),
    };
  }
  return walk;
}

let standardProperties: string[] | null = null;

/**
 * The properties a clone is given. A computed style also lists the page's custom properties (hundreds on this site),
 * and the library would copy them onto every element, about 20 KB each, though nothing in a clone refers to one:
 * every value it is given is already computed.
 */
function styleProperties(): string[] {
  if (!standardProperties) {
    const style = getComputedStyle(document.documentElement);
    standardProperties = [];
    for (let i = 0; i < style.length; i++) {
      const name = style.item(i);
      if (!name.startsWith('--')) standardProperties.push(name);
    }
  }
  return standardProperties;
}

function yieldToEventLoop(): Promise<void> {
  return new Promise((resolve) => {
    const channel = new MessageChannel();
    channel.port1.onmessage = () => {
      channel.port1.close();
      resolve();
    };
    channel.port2.postMessage(0);
  });
}

/**
 * The library measures default styles in a hidden `srcdoc` iframe it creates mid-clone. That frame has no body until
 * its navigation commits, which happens at our first yield, so the clone would resume into a document that cannot
 * be written to. Wait for its load before going on.
 */
async function waitForStyleSandbox(frame: HTMLIFrameElement | undefined | null): Promise<void> {
  if (!frame) return;
  const win = frame.contentWindow;
  if (win && win.location.href === 'about:srcdoc' && win.document.readyState === 'complete') return;
  await new Promise<void>((resolve) => {
    const done = () => {
      clearTimeout(timer);
      frame.removeEventListener('load', done);
      resolve();
    };
    const timer = setTimeout(done, 250);
    frame.addEventListener('load', done);
  });
}

function pageBackground(): string {
  for (const el of [document.documentElement, document.body]) {
    const c = getComputedStyle(el).backgroundColor;
    if (c && alphaOf(c) > 0) return c;
  }
  return '#fff';
}

/**
 * Makes every box take pointer events until the returned function is called, so a hit test lists what is painted
 * there and not only what can be clicked: an open dialog switches the pointer off for the whole page under it, and a
 * backdrop usually ignores it by design. Called and released in one task, so nothing is drawn or clicked meanwhile.
 */
function hitEveryBox(): () => void {
  const sheet = new CSSStyleSheet();
  // The takeover's own canvas, there during a recapture, must not answer for the page under it.
  sheet.replaceSync(
    `*, *::before, *::after { pointer-events: auto !important; } [${OVERLAY_ATTR}] { pointer-events: none !important; }`,
  );
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  return () => {
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((s) => s !== sheet);
  };
}

/** Whether a sticky box is held at the window's edge by its offset, so a scroll leaves it where it is. */
function stuckToWindow(el: Element, r: DOMRect): boolean {
  const s = getComputedStyle(el);
  const top = Number.parseFloat(s.top);
  const bottom = Number.parseFloat(s.bottom);
  const height = document.documentElement.clientHeight;
  return (
    (Number.isFinite(top) && Math.abs(r.top - top) < 1) ||
    (Number.isFinite(bottom) && Math.abs(height - r.bottom - bottom) < 1)
  );
}

/** Captures the largest centered square of the layout viewport. Resolves null on any refusal, taint or abort. */
export async function capturePageSquare(signal: AbortSignal): Promise<PageCapture | null> {
  if (signal.aborted) return null;
  let onAbort: (() => void) | null = null;
  let deadline: ReturnType<typeof setTimeout> | null = null;
  // Set at the deadline, so a clone still in progress stops at its next box.
  let expired = false;
  let endHitTests: (() => void) | null = null;
  const marked: Element[] = [];
  const unmark = () => {
    for (const el of marked) {
      el.removeAttribute(MARK);
      el.removeAttribute(PIN);
      el.removeAttribute(AUTO);
      el.removeAttribute(PLANE);
      el.removeAttribute(LETTER);
      el.removeAttribute(PART);
      el.removeAttribute(FAMILY);
      el.removeAttribute(SNAP);
      el.removeAttribute(LEAD);
      el.removeAttribute(RENDER);
      el.removeAttribute(SIZE);
      el.removeAttribute(HOLD);
      el.removeAttribute(STATE);
      el.removeAttribute(BARE);
      el.removeAttribute(SEAL);
      el.removeAttribute(SHIFT);
    }
    marked.length = 0;
  };
  try {
    const aborted = new Promise<never>((_, reject) => {
      onAbort = () => reject(new Error('aborted'));
      signal.addEventListener('abort', onAbort, { once: true });
      deadline = setTimeout(() => {
        expired = true;
        reject(new Error('deadline'));
      }, CAPTURE_DEADLINE_MS);
    });
    // The loser of a race must not surface as an unhandled rejection.
    handled(aborted);
    const guard = <T>(p: Promise<T>): Promise<T> => {
      handled(p);
      return Promise.race([p, aborted]);
    };

    const root = document.documentElement;
    const cw = root.clientWidth;
    const ch = root.clientHeight;
    const size = Math.min(cw, ch);
    if (size <= 0) return null;
    const square: Square = { left: Math.floor((cw - size) / 2), top: Math.floor((ch - size) / 2), size };

    const disc = discover(square);
    if (!disc) return null;
    // A layer the page paints over (a sticky stage behind the sections after it) is drawn before the base. Samples
    // across the layer let the browser's hit test decide; an element of the base is one that is inside no layer and
    // is not an ancestor of this layer.
    endHitTests = hitEveryBox();
    for (const l of disc.layers) {
      if (l.fixed && l.z < 0) continue;
      const samples = hitGrid(l.el.getBoundingClientRect(), square).map((p) => document.elementsFromPoint(p.x, p.y));
      l.under = baseOverLayer(
        samples,
        (el) => l.el.contains(el),
        (el) => !disc.layers.some((k) => k.el.contains(el)) && !el.contains(l.el),
      );
    }
    const order = paintOrder(disc.layers);
    const covered = applyCover(order.below, order.above);
    const baseKept = covered.base;
    // Layers of different stacking contexts are not ordered by z-index: the browser's hit test settles them.
    const sorted = [...covered.below, ...covered.above];
    const cover = sorted.find((l) => l.covers);
    const hidden = new Set<Layer>();
    if (cover) {
      for (const l of sorted.slice(sorted.indexOf(cover) + 1)) {
        const point = hitPoint(l.el.getBoundingClientRect(), square);
        if (!point) continue;
        const hits = document.elementsFromPoint(point.x, point.y);
        if (
          coverHidesLayer(
            hits,
            (el) => cover.el.contains(el),
            (el) => l.el.contains(el),
          )
        ) {
          hidden.add(l);
        }
      }
    }
    endHitTests();
    const below = covered.below.filter((l) => !hidden.has(l));
    const above = covered.above.filter((l) => !hidden.has(l));
    const keptLayers = [...below, ...above];

    // Step 4 over every group that is cloned; the budget is shared.
    const laidOutAt = layoutZoom();
    const count = {
      n: 0,
      reach: { boxes: 0, known: new Map<Element, boolean>() },
      // Only where the page is laid out at another zoom than a picture is does a picture measure a font differently.
      // Where the copy is laid out as the page is, a font matters only on a page with web fonts.
      fonts: laidOutAt === 1 && document.fonts.size === 0 ? null : new Map<string, FontProbe>(),
    };
    const snaps = originSnaps();
    const walks = new Map<Element, GroupWalk>();
    if (baseKept) {
      const w = walkGroup(document.body, true, square, disc, count, 64 * laidOutAt);
      if (!w) return null;
      walks.set(document.body, w);
    }
    for (const l of keptLayers) {
      if (l.canvas) continue;
      const w = walkGroup(l.el, false, square, disc, count, 64 * laidOutAt);
      if (!w) return null;
      walks.set(l.el, w);
    }

    const findings = count.fonts && fontFindings(count.fonts, laidOutAt !== 1);

    // Step 5: what sits behind a plate or a negative layer must not be painted over it.
    const basePlates = disc.plates.filter((p) => !p.layer).map((p) => p.canvas);
    // Drawn before the layers under the page, and after them: a plate's boxes cover a layer under the page (a map's
    // column over the sky), where the boxes that hold such a layer are under it.
    const baseUnder = new Set<Element>([document.body]);
    const plateUnder = new Set<Element>();
    if (baseKept) {
      for (const l of below) ancestorsBelow(l.el, document.body, baseUnder);
      for (const p of basePlates) ancestorsBelow(p, document.body, plateUnder);
      for (const el of baseUnder) plateUnder.delete(el);
    }
    const baseUnderAll = new Set<Element>([...baseUnder, ...plateUnder]);
    const layerUnder = new Map<Layer, Set<Element>>();
    for (const l of keptLayers) {
      if (l.canvas || !l.plates.length) continue;
      const set = new Set<Element>([l.el]);
      for (const p of l.plates) ancestorsBelow(p, l.el, set);
      layerUnder.set(l, set);
    }

    const scale = Math.min(window.devicePixelRatio || 1, CAPTURE_MAX_SCALE, CAPTURE_MAX_SIDE / size);
    const side = Math.round(size * scale);
    // The copy is laid out at the picture's scale where the page is laid out at the screen's, so that both round
    // to the same pixels.
    const zoom = laidOutAt === 1 ? 1 : scale;
    // The square's corner on the picture of the window: a whole pixel, so that nothing is drawn between two.
    const origin = { x: Math.round(square.left * scale), y: Math.round(square.top * scale) };
    // Started here so the proxy requests run while the library loads and the page is cloned.
    const fetchImage = createImageFetch(collectImageSources(square), scale);

    const { createContext, destroyContext, domToCanvas } = await guard(import('modern-screenshot'));
    if (signal.aborted) return null;

    const letters = firstLetters();
    const parts = controlParts(zoom);
    let nodes = 0;
    // The clone in progress; its hidden iframe is the one `waitForStyleSandbox` waits for.
    let cloning: Awaited<ReturnType<typeof createContext>> | null = null;
    // The font-family value last added to the clone in progress; most boxes repeat their parent's.
    let lastFamily = '';
    // Step 6 reads the marks and the margin pins off each clone; step 8 drops the <picture> sources.
    const onCloneEachNode = async (node: Node) => {
      if (signal.aborted || expired) throw new Error('aborted');
      if (node.nodeType !== 1) return;
      const el = node as Element;
      // The library inlines the <img> the browser chose, but a <source> still outranks it and points at a URL the
      // rendered SVG cannot load, so every <picture> would come out blank.
      if (el instanceof HTMLPictureElement) for (const s of el.querySelectorAll(':scope > source')) s.remove();
      const mark = el.getAttribute(MARK);
      if (mark) {
        el.removeAttribute(MARK);
        const style = (el as HTMLElement).style;
        if (mark === 'hide') style.setProperty('opacity', '0', 'important');
        else style.setProperty('background', 'transparent', 'important');
      }
      // A web font the page does not draw this box in (it arrived too late) would be drawn in the copy, which is
      // styled afresh: the copy asks for the families after it.
      const drawn = el.getAttribute(FAMILY);
      if (drawn !== null) {
        el.removeAttribute(FAMILY);
        (el as HTMLElement).style.setProperty('font-family', drawn);
      }
      // The library embeds a web font only where text uses it, but a font with no text in the square still sets the
      // height of the lines its boxes lay out (an icon button on a line of its own), so each kept box names its fonts.
      const family = el.childNodes.length > 0 ? (el as HTMLElement).style?.fontFamily : '';
      if (family && family !== lastFamily && cloning) {
        lastFamily = family;
        for (const name of fontFamilyNames(family)) {
          if (!cloning.fontFamilies.has(name)) cloning.fontFamilies.set(name, new Set());
        }
      }
      const inline = (el as HTMLElement).style as CSSStyleDeclaration | undefined;
      if (inline) {
        const measured = el.getAttribute(SIZE)?.split(',');
        if (measured) el.removeAttribute(SIZE);
        (['width', 'height'] as const).forEach((prop, i) => {
          // A style writes a number out to six digits, which is what a measured size has too many of; what stands
          // in a `var()` is written out as it was given. Nothing in the copy sets the property named.
          const exact = measured?.[i]
            ? `var(--mjify-unset, ${measured[i]})`
            : layoutPx(inline.getPropertyValue(prop), 64 * zoom);
          if (exact) inline.setProperty(prop, exact, inline.getPropertyPriority(prop));
        });
        // A border is a whole number of device pixels, reported to six digits and cut down to whole pixels again when
        // read: four pixels on a screen with three to the CSS pixel come back as 1.33333px, which is three.
        if (zoom !== 1) {
          for (const prop of BORDER_WIDTHS) {
            const exact = layoutPx(inline.getPropertyValue(prop), zoom);
            if (exact) inline.setProperty(prop, exact, inline.getPropertyPriority(prop));
          }
        }
        // A table's computed height counts its caption, and as a set height it is given to the rows alone, which
        // stretch to fill it. The rows carry their own heights; an emptied table has only the set one.
        // The clone names its display only where it is not its tag's own.
        const shown = inline.display;
        const table = shown === 'table' || shown === 'inline-table' || (shown === '' && el instanceof HTMLTableElement);
        if (table && el.childNodes.length > 0) {
          inline.removeProperty('height');
          inline.removeProperty('block-size');
        }
        // A box of a formula is laid out from its content and its font, and its computed height is that of its ink
        // (an operator's is its glyph's). Set on the clone, that height moves the box's baseline and its row grows.
        // The table parts of a formula are table boxes like any other and keep theirs.
        if (el.namespaceURI === MATHML && !MATH_TABLE_PARTS.has(el.localName)) {
          inline.removeProperty('height');
          inline.removeProperty('block-size');
        }
        // The properties whose images the library goes on to fetch.
        for (const prop of IMAGE_PROPERTIES) {
          const value = inline.getPropertyValue(prop);
          if (!value || value === 'none') continue;
          const shielded = shieldInnerReferences(value);
          if (shielded !== value) inline.setProperty(prop, shielded, inline.getPropertyPriority(prop));
        }
      }
      for (const index of el.getAttribute(LETTER)?.split(' ') ?? []) {
        const letter = letters[Number(index)];
        if (!letter || !cloning) continue;
        for (const name of letter.families) {
          if (!cloning.fontFamilies.has(name)) cloning.fontFamilies.set(name, new Set());
        }
        // A first letter inherits its fill colour and cannot be given one. The clone's is a fixed colour, so where
        // the page's follows the text colour the clone's must too, or the letter keeps its paragraph's colour.
        if (letter.fillFollowsColor) (el as HTMLElement).style.setProperty('-webkit-text-fill-color', 'currentcolor');
      }
      for (const index of el.getAttribute(PART)?.split(' ') ?? []) {
        const part = parts[Number(index)];
        if (!part || !cloning) continue;
        for (const name of part.families) {
          if (!cloning.fontFamilies.has(name)) cloning.fontFamilies.set(name, new Set());
        }
      }
      const autos = el.getAttribute(AUTO);
      if (autos !== null) {
        el.removeAttribute(AUTO);
        const style = (el as HTMLElement).style;
        for (const side of autos.split(' ')) style.setProperty(`margin-${side}`, 'auto');
        // The copied style also holds the logical margins, and written out and read back they come after the
        // physical ones and win. The physical ones carry the same values.
        for (const prop of LOGICAL_MARGINS) style.removeProperty(prop);
      }
      const lead = el.getAttribute(LEAD);
      if (lead !== null) {
        el.removeAttribute(LEAD);
        (el as HTMLElement).style.setProperty('line-height', `${lead}px`);
      }
      const rendering = el.getAttribute(RENDER);
      if (rendering !== null) {
        el.removeAttribute(RENDER);
        (el as HTMLElement).style.setProperty('text-rendering', rendering);
      }
      const snap = el.getAttribute(SNAP);
      if (snap !== null) {
        el.removeAttribute(SNAP);
        const style = (el as HTMLElement).style;
        if (!style.position || style.position === 'static') style.setProperty('position', 'relative');
        style.setProperty(
          'inset',
          snap
            .split(' ')
            .map((v) => `${v}px`)
            .join(' '),
        );
      }
      if (el.hasAttribute(BARE)) {
        el.removeAttribute(BARE);
        (el as HTMLElement).style.setProperty('scrollbar-width', 'none', 'important');
      }
      const shift = el.getAttribute(SHIFT);
      if (shift !== null) {
        el.removeAttribute(SHIFT);
        const style = (el as HTMLElement).style;
        const [left, top] = shift.split(' ').map(Number);
        const own = style.transform && style.transform !== 'none' ? ` ${style.transform}` : '';
        style.setProperty('transform', `translate(${-left}px, ${-top}px)${own}`);
      }
      if (el.hasAttribute(SEAL)) {
        el.removeAttribute(SEAL);
        const style = (el as HTMLElement).style;
        style.setProperty('display', style.display === 'list-item' ? 'list-item flow-root' : 'flow-root');
      }
      const state = el.getAttribute(STATE);
      if (state !== null) {
        el.removeAttribute(STATE);
        el.toggleAttribute(el instanceof HTMLOptionElement ? 'selected' : 'checked', state === 'on');
      }
      // A text area shows its value, which the library writes on the clone as an attribute a text area does not
      // read; its children are the text it had when the page loaded, with whatever a script has put among them.
      if (el instanceof HTMLTextAreaElement) el.textContent = el.getAttribute('value') ?? '';
      const hold = el.getAttribute(HOLD);
      if (hold !== null) {
        el.removeAttribute(HOLD);
        const style = (el as HTMLElement).style;
        for (const side of hold.split(' ')) {
          const [name, value] = side.split('=');
          style.setProperty(name!, value ?? 'auto');
        }
        // As with the margins: the logical offsets come after the physical ones and would win.
        for (const prop of LOGICAL_INSETS) style.removeProperty(prop);
      }
      const pin = el.getAttribute(PIN);
      if (pin !== null) {
        el.removeAttribute(PIN);
        const [top, bottom] = pin.split(',');
        const style = (el as HTMLElement).style;
        if (top) style.setProperty('margin-top', `${top}px`);
        if (bottom) style.setProperty('margin-bottom', `${bottom}px`);
      }
      if (++nodes % CAPTURE_YIELD_EVERY !== 0) return;
      await yieldToEventLoop();
      await waitForStyleSandbox(cloning?.sandbox);
    };

    const faces = new Set<string>();
    // The families this capture's clones name, for the captures after it.
    const met = new Set<string>();
    // Whether the page draws with a face, by family, style, weight and range; measured once per capture.
    const inUse = new Map<string, boolean>();
    const faceKey = faceIdentity;
    // Undefined lets the library scan the stylesheets and download the fonts; a text makes it use that instead.
    const fontOption = () => (fontFaces === null ? undefined : { cssText: [...fontFaces].join('\n') || NO_FONT_FACES });

    // `frame`: the size of the picture where it is not the group's own box (the page, a layer with room around it).
    const domImage = async (
      group: Element,
      extraStyle: Partial<CSSStyleDeclaration>,
      isBase: boolean,
      frame: { width: number; height: number } | null,
    ) => {
      const w = walks.get(group)!;
      const underOthers = isBase ? baseUnderAll : (layerUnder.get(layers.get(group)!) ?? new Set<Element>());
      // Whether the library looks the fonts up for this clone, as it does until a capture has finished.
      let scans = fontFaces === null;
      const context = await guard(
        createContext(group, {
          scale,
          timeout: CAPTURE_MEDIA_TIMEOUT_MS,
          fetchFn: fetchImage,
          onCloneEachNode,
          // Runs once the clone is whole and before its fonts are embedded: a family no earlier capture named is
          // not in the rules kept from them, so this clone's are looked up afresh.
          onCloneNode: async () => {
            for (const name of context.fontFamilies.keys()) {
              met.add(name);
              if (scans || fontFamiliesMet.has(name)) continue;
              scans = true;
              // No text to use: the library scans.
              context.font = {};
            }
            // The sheet holds the rules of the generated boxes so far; the fonts are added after this.
            for (const node of context.svgStyleElement?.childNodes ?? []) {
              if (!(node instanceof Text)) continue;
              let css = layoutSizesIn(node.data, zoom);
              if (css.includes('url(')) css = await embedCssImages(css, GENERATED_IMAGE_PROPERTIES, fetchImage);
              if (css !== node.data) node.data = css;
            }
          },
          includeStyleProperties: styleProperties(),
          font: fontOption(),
          filter: (node) => {
            if (node.nodeType === 1) {
              const el = node as Element;
              if (w.omit.has(el)) return false;
              // The library reads an in-flow canvas synchronously after this returns.
              if (el instanceof HTMLCanvasElement) redrawCanvasNow(el);
            }
            const parent = node.parentNode;
            return !(parent && w.pruned.has(parent as Element));
          },
          style: underOthers.has(group) ? { ...extraStyle, background: 'transparent' } : extraStyle,
          ...(frame ?? {}),
          ...(isBase ? { features: { restoreScrollPosition: true } } : {}),
          onCreateForeignObjectSvg: (svg) => {
            // The library draws again only for the engines and content it knows to need it. Where it would not, one
            // redraw: the first draw starts the embedded fonts loading and they apply a task later.
            if (cloning && cloning.drawImageCount === 0) {
              cloning.drawImageCount = 1;
              cloning.drawImageInterval = CAPTURE_REDRAW_MS;
            }
            // The library lays the copy out at one CSS pixel to the unit and magnifies the picture, so its boxes and
            // lines settle on whole CSS pixels where the page's settle on device pixels. Laid out at the picture's
            // own scale, they settle where the page's do.
            const copy = svg.querySelector('foreignObject')?.firstElementChild;
            if (copy instanceof HTMLElement) {
              // The picture is as many whole pixels as the library's canvas, so that it is drawn one to one.
              const width = Math.floor(Number(svg.getAttribute('width')) * scale + 1e-6) * (zoom / scale);
              const height = Math.floor(Number(svg.getAttribute('height')) * scale + 1e-6) * (zoom / scale);
              svg.setAttribute('width', String(width));
              svg.setAttribute('height', String(height));
              svg.setAttribute('viewBox', `0 0 ${width} ${height}`);
              if (zoom !== 1) copy.style.setProperty('zoom', String(zoom));
            }
            const style = svg.querySelector('style');
            const text = style?.textContent ?? '';
            const rules = fontFaceRules(text);
            if (scans) for (const rule of rules) faces.add(rule.text);
            // Only the faces the page draws with are embedded: one it gave up on would apply in the capture. It
            // stays as a face that cannot load, so text that asks for it falls back the way it does on the page.
            const unjudged = rules.filter((rule) => !inUse.has(faceKey(rule)));
            if (unjudged.length) {
              const used = facesInUse(unjudged);
              for (const rule of unjudged) inUse.set(faceKey(rule), used.has(rule));
            }
            if (style && rules.length) {
              const settled = withFailedFontFaces(text, (rule) => !inUse.get(faceKey(rule)));
              if (settled !== text) style.textContent = settled;
            }
            let letterCss = '';
            const styled = new Set<string>();
            for (const el of svg.querySelectorAll(`[${LETTER}]`)) {
              for (const index of el.getAttribute(LETTER)?.split(' ') ?? []) {
                const letter = letters[Number(index)];
                if (!letter?.css || styled.has(index)) continue;
                styled.add(index);
                letterCss += `[${LETTER}~="${index}"]${letter.pseudo}{${letter.css}}\n`;
              }
            }
            for (const el of svg.querySelectorAll(`[${PART}]`)) {
              for (const index of el.getAttribute(PART)?.split(' ') ?? []) {
                const part = parts[Number(index)];
                if (part?.css) letterCss += `[${PART}~="${index}"]${part.pseudo}{${part.css}}\n`;
              }
            }
            if (letterCss) {
              const sheet =
                style ?? svg.insertBefore(svg.ownerDocument.createElementNS(SVG_NS, 'style'), svg.firstChild);
              sheet.appendChild(svg.ownerDocument.createTextNode(letterCss));
            }
            // Innermost first: a picture holds the pictures of the boxes inside it.
            const planes = [...svg.querySelectorAll<HTMLElement>(`[${PLANE}]`)].reverse();
            for (const el of planes) planeAsPicture(el, svg.querySelector('style')?.textContent ?? '');
            adoptDefinitions(svg);
          },
        }),
      );
      cloning = context;
      lastFamily = '';
      try {
        for (const el of underOthers) {
          if (el === group) continue;
          el.setAttribute(MARK, 'under');
          marked.push(el);
        }
        for (const el of w.hide) {
          el.setAttribute(MARK, 'hide');
          marked.push(el);
        }
        for (const [el, p] of w.pins) {
          el.setAttribute(PIN, `${pinValue(p.marginTop)},${pinValue(p.marginBottom)}`);
          marked.push(el);
        }
        for (const [el, sides] of w.autos) {
          el.setAttribute(AUTO, sides);
          marked.push(el);
        }
        for (const [el, part] of w.planes) {
          el.setAttribute(PLANE, part);
          marked.push(el);
        }
        for (const [el, lead] of w.leads) {
          el.setAttribute(LEAD, String(lead));
          marked.push(el);
        }
        for (const [el, size] of w.sizes) {
          el.setAttribute(SIZE, size);
          marked.push(el);
        }
        for (const [el, sides] of w.holds) {
          el.setAttribute(HOLD, sides);
          marked.push(el);
        }
        for (const el of w.bare) {
          el.setAttribute(BARE, '');
          marked.push(el);
        }
        for (const el of w.sealed) {
          el.setAttribute(SEAL, '');
          marked.push(el);
        }
        for (const [el, shift] of w.shifts) {
          el.setAttribute(SHIFT, shift);
          marked.push(el);
        }
        for (const [el, state] of fieldStates(group)) {
          el.setAttribute(STATE, state);
          marked.push(el);
        }
        if (findings && laidOutAt !== 1) {
          const boxes = w.texts.map((t) => ({
            parent: t.parent,
            rendering: t.rendering,
            unmoved: findings.get(t.font)?.unmoved ?? false,
          }));
          for (const [i, rendering] of renderingMarks(boxes)) {
            const el = w.texts[i]!.el;
            el.setAttribute(RENDER, rendering);
            marked.push(el);
          }
        }
        if (findings) {
          for (const t of w.texts) {
            const family = findings.get(t.font)?.family;
            if (!family) continue;
            t.el.setAttribute(FAMILY, family);
            marked.push(t.el);
          }
        }
        for (const [el, by] of snaps) {
          if (!group.contains(el) || (Math.abs(by.x) < 0.001 && Math.abs(by.y) < 0.001)) continue;
          // An offset, not a transform: the browser rounds what a transform moves before it moves it.
          const cs = getComputedStyle(el);
          const at = cs.position === 'static' ? [0, 0, 0, 0] : [px(cs.top), px(cs.right), px(cs.bottom), px(cs.left)];
          const inset = [at[0] + by.y, at[1] - by.x, at[2] - by.y, at[3] + by.x];
          el.setAttribute(SNAP, inset.map(pinValue).join(' '));
          marked.push(el);
        }
        letters.forEach((letter, index) => {
          if (!group.contains(letter.el)) return;
          const had = letter.el.getAttribute(LETTER);
          letter.el.setAttribute(LETTER, had === null ? String(index) : `${had} ${index}`);
          marked.push(letter.el);
        });
        parts.forEach((part, index) => {
          if (!group.contains(part.el)) return;
          const had = part.el.getAttribute(PART);
          part.el.setAttribute(PART, had === null ? String(index) : `${had} ${index}`);
          marked.push(part.el);
        });
        return await guard(domToCanvas(context));
      } finally {
        unmark();
        // The library destroys a context only when a clone completes, so an aborted clone would leave its iframe in the page.
        destroyContext(context);
        if (cloning === context) cloning = null;
      }
    };
    const layers = new Map<Element, Layer>(keptLayers.map((l) => [l.el, l]));

    // The base goes first so its text decides the fonts kept for later captures.
    const images = new Map<Element, HTMLCanvasElement>();
    // Where on the capture a layer's picture starts, for one that is not the plain picture of its box.
    const corners = new Map<Element, { x: number; y: number }>();
    if (baseKept) {
      images.set(
        document.body,
        await domImage(
          document.body,
          {
            transform: `translate(${-window.scrollX}px, ${-window.scrollY}px)`,
            transformOrigin: '0 0',
            overflow: 'visible',
            // The library strips the root's margin, which would shift everything by the browser's default.
            margin: getComputedStyle(document.body).margin,
          },
          true,
          { width: cw, height: ch },
        ),
      );
    }
    for (const l of keptLayers) {
      if (l.canvas) continue;
      const { ink } = walks.get(l.el)!;
      const own = getComputedStyle(l.el);
      // A fixed box keeps the margins of what it holds inside itself. Its clone is not fixed, and a block's first
      // margin would run out through its top and join the clone's own: the clone is made to hold them too.
      const placed: Record<string, string> = { transform: 'none', translate: 'none', margin: '0' };
      if (l.fixed && own.display === 'block') placed.display = 'flow-root';
      if (l.fixed && own.display === 'list-item') placed.display = 'flow-root list-item';
      const box = l.el.getBoundingClientRect();
      // A scaled layer keeps the plain picture of its box, stretched to where it is. So does an inline box, which
      // takes no margin above it and no size.
      const unscaled =
        l.el instanceof HTMLElement &&
        own.display !== 'inline' &&
        Math.abs(box.width - l.el.offsetWidth) < 1 &&
        Math.abs(box.height - l.el.offsetHeight) < 1;
      if (!unscaled) {
        images.set(l.el, await domImage(l.el, placed, false, null));
        continue;
      }
      const room = ink.top + ink.right + ink.bottom + ink.left > 0;
      const whole = (v: number) => Math.abs(v - Math.round(v)) < 1e-3;
      if (!room && whole(box.left * scale) && whole(box.top * scale)) {
        // Drawn one to one where the box is. The library would size the picture from the box and cut it down to
        // whole pixels, a pixel short where a measured side reads a hair under a whole number; stretched back over
        // the box, that moves the text at its far side.
        corners.set(l.el, {
          x: Math.round(box.left * scale) - origin.x,
          y: Math.round(box.top * scale) - origin.y,
        });
        images.set(
          l.el,
          await domImage(l.el, { ...placed, width: `${box.width}px`, height: `${box.height}px` }, false, {
            width: wholePictureSide(box.width, scale),
            height: wholePictureSide(box.height, scale),
          }),
        );
        continue;
      }
      // Any other layer's picture has room around the box for what the layer draws outside it (a shadow, an outline,
      // a box that hangs off it) and is drawn on whole pixels: the browser moves a layer that sits at a fraction of
      // a pixel but keeps its text on whole ones, and a picture drawn at a fraction would smear the text.
      const left = box.left - ink.left;
      const top = box.top - ink.top;
      const laid = !carried(l.el);
      const fx = laid ? pastGrid(left, zoom) : 0;
      const fy = laid ? pastGrid(top, zoom) : 0;
      corners.set(l.el, {
        x: Math.round((left - fx) * scale) - origin.x,
        y: Math.round((top - fy) * scale) - origin.y,
      });
      // The library sizes the clone to the picture, so the clone gets its own size back; and it drops the clone's
      // position, which the boxes placed inside the layer are measured from once the clone is no longer in the
      // picture's corner. Positioned again, it must not be offset.
      images.set(
        l.el,
        await domImage(
          l.el,
          {
            ...placed,
            position: 'relative',
            inset: 'auto',
            margin: `${ink.top + fy}px 0 0 ${ink.left + fx}px`,
            width: own.width,
            height: own.height,
          },
          false,
          {
            width: wholePictureSide(Math.ceil(box.width + fx) + ink.left + ink.right, scale),
            height: wholePictureSide(Math.ceil(box.height + fy) + ink.top + ink.bottom, scale),
          },
        ),
      );
    }
    if (signal.aborted) return null;
    fontFaces ??= new Set();
    for (const face of faces) fontFaces.add(face);
    for (const name of met) fontFamiliesMet.add(name);

    // Step 12: compose.
    const out = document.createElement('canvas');
    out.width = side;
    out.height = side;
    const ctx = out.getContext('2d');
    if (!ctx) return null;
    ctx.fillStyle = pageBackground();
    ctx.fillRect(0, 0, side, side);

    const underRects = (els: Iterable<Element>) => {
      for (const el of outermostFirst(els)) {
        const color = getComputedStyle(el).backgroundColor;
        if (alphaOf(color) <= 0) continue;
        const r = el.getBoundingClientRect();
        ctx.fillStyle = color;
        ctx.fillRect(r.left * scale - origin.x, r.top * scale - origin.y, r.width * scale, r.height * scale);
      }
    };
    const drawCanvas = (canvas: HTMLCanvasElement) => {
      redrawCanvasNow(canvas);
      const r = canvas.getBoundingClientRect();
      const opacity = Number.parseFloat(getComputedStyle(canvas).opacity);
      ctx.globalAlpha = Number.isFinite(opacity) ? opacity : 1;
      ctx.drawImage(canvas, r.left * scale - origin.x, r.top * scale - origin.y, r.width * scale, r.height * scale);
      ctx.globalAlpha = 1;
    };
    const drawLayer = (l: Layer) => {
      if (l.canvas) {
        drawCanvas(l.el as HTMLCanvasElement);
        return;
      }
      const under = layerUnder.get(l);
      if (under) underRects(under);
      for (const p of l.plates) drawCanvas(p);
      const image = images.get(l.el)!;
      const corner = corners.get(l.el);
      if (corner) {
        ctx.drawImage(image, corner.x, corner.y);
        return;
      }
      const r = l.el.getBoundingClientRect();
      ctx.drawImage(image, r.left * scale - origin.x, r.top * scale - origin.y, r.width * scale, r.height * scale);
    };

    if (baseKept) underRects(baseUnder);
    for (const l of below) drawLayer(l);
    if (baseKept) {
      underRects(plateUnder);
      for (const p of basePlates) drawCanvas(p);
      ctx.drawImage(images.get(document.body)!, origin.x, origin.y, side, side, 0, 0, side, side);
    }
    for (const l of above) drawLayer(l);
    if (signal.aborted) return null;

    // A tainted canvas throws here, and the takeover could not read it back.
    ctx.getImageData(0, 0, 1, 1);
    const still = above.flatMap((l) => {
      const r = l.el.getBoundingClientRect();
      if (!l.fixed && !stuckToWindow(l.el, r)) return [];
      const left = Math.max(r.left, square.left);
      const top = Math.max(r.top, square.top);
      const right = Math.min(r.right, square.left + size);
      const bottom = Math.min(r.bottom, square.top + size);
      if (right <= left || bottom <= top) return [];
      return [{ left: left - square.left, top: top - square.top, width: right - left, height: bottom - top }];
    });
    return { canvas: out, side, scale, rect: { left: square.left, top: square.top, size }, still };
  } catch {
    return null;
  } finally {
    endHitTests?.();
    unmark();
    if (deadline !== null) clearTimeout(deadline);
    if (onAbort) signal.removeEventListener('abort', onAbort);
  }
}
