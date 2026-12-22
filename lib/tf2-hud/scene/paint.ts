/**
 * Scene → Canvas2D. Pure drawing: nothing here decides layout.
 *
 * The caller sets up the transform (scene pixels → backing-store pixels) before
 * calling, so one scene renders crisply at any display size and device pixel
 * ratio. Text, borders and images are clipped to their panel like VGUI does.
 */

import { baselineOf, fontCss } from '../assets/fonts';
import type { ImageStore } from '../assets/images';
import type { Rgba } from '../scheme/scheme';
import { rgbaCss } from '../scheme/scheme';
import type { BorderOp, DrawOp, FitFont, ImageOp, PanelNode, Scene, TextOp } from './types';

export interface PaintOptions {
  images: ImageStore;
  /** Faint outline round every shown panel (the "show bounds" aid). */
  showBounds?: boolean;
  /** Leave the labelled box off these panels: something else (the 3D model layer) draws them. */
  skipDynamic?: (node: PanelNode) => boolean;
  /**
   * Draw nothing for a texture that cannot be found, instead of the engine's checkerboard. The in-game
   * HUD sets it: the base pack does not ship every texture, and that is not the HUD's fault.
   */
  hideMissing?: boolean;
}

function clipTo(
  g: CanvasRenderingContext2D,
  r: {
    x: number;
    y: number;
    w: number;
    h: number;
  },
) {
  g.beginPath();
  g.rect(r.x, r.y, r.w, r.h);
  g.clip();
}

function roundRect(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  const rad = Math.min(r, w / 2, h / 2);
  g.beginPath();
  if (rad > 0) g.roundRect(x, y, w, h, rad);
  else g.rect(x, y, w, h);
}

/** Scripts whose letters join or stack: drawn a line at a time, since a letter's own width is not its share of it. */
const SHAPED = /\p{M}|\u200d|[\u0590-\u109f\ufb1d-\ufefc]|\p{Extended_Pictographic}/u;

const advances = new Map<string, Map<string, number>>();

/** A character's width in the context's font: whole pixels, no kerning (`GetCharacterWidth`). */
function advance(g: CanvasRenderingContext2D, ch: string): number {
  let per = advances.get(g.font);
  if (!per) {
    if (advances.size > 400) advances.clear();
    advances.set(g.font, (per = new Map()));
  }
  let w = per.get(ch);
  if (w === undefined) per.set(ch, (w = Math.round(g.measureText(ch).width)));
  return w;
}

function lineWidth(g: CanvasRenderingContext2D, line: string): number {
  if (SHAPED.test(line)) return Math.ceil(g.measureText(line).width);
  let w = 0;
  for (const ch of line) w += advance(g, ch);
  return w;
}

let ruler: CanvasRenderingContext2D | null | undefined;
/** How wide a line is in a font (`GetContentSize`), for what the game sizes to its words. A guess without a canvas. */
export function lineWidthOf(text: string, font: Pick<FitFont, 'fontName' | 'px' | 'weight'> & { italic?: boolean }): number {
  if (ruler === undefined) ruler = typeof document === 'undefined' ? null : document.createElement('canvas').getContext('2d');
  if (!ruler) return Math.round(text.length * font.px * 0.55);
  ruler.fontKerning = 'none';
  ruler.font = fontCss(font.fontName, font.px, font.weight, font.italic ?? false);
  return lineWidth(ruler, text);
}

/** Break at white space where a line passes `max`; a word longer than a line breaks where it passes. */
function wrapLines(g: CanvasRenderingContext2D, text: string, max: number): string[] {
  const lines: string[] = [];
  for (const para of text.split('\n')) {
    if (SHAPED.test(para)) {
      let line = '';
      for (const word of para.split(/(\s+)/)) {
        if (line && lineWidth(g, line + word) > max) {
          lines.push(line);
          line = word.trimStart();
        } else line += word;
      }
      lines.push(line);
      continue;
    }
    let line = '';
    let width = 0;
    for (const word of para.split(/(\s+)/)) {
      const w = lineWidth(g, word);
      if (width + w <= max) {
        line += word;
        width += w;
        continue;
      }
      if (!word.trim()) continue;
      if (line) lines.push(line);
      line = '';
      width = 0;
      for (const ch of word) {
        const cw = advance(g, ch);
        if (line && width + cw > max) {
          lines.push(line);
          line = '';
          width = 0;
        }
        line += ch;
        width += cw;
      }
    }
    lines.push(line);
  }
  return lines;
}

/** `TextImage::RecalculateEllipsesPosition`: a line that does not fit ends in three dots. */
function ellipsized(g: CanvasRenderingContext2D, line: string, max: number): string {
  if (lineWidth(g, line) <= max) return line;
  const dots = 3 * advance(g, '.');
  const chars = [...line];
  let cut = 1;
  if (SHAPED.test(line)) while (cut < chars.length && lineWidth(g, chars.slice(0, cut + 1).join('')) + dots <= max) cut++;
  else for (let x = advance(g, chars[0]); cut < chars.length && x + advance(g, chars[cut]) + dots <= max; cut++) x += advance(g, chars[cut]);
  return `${chars.slice(0, cut).join('')}...`;
}

/** The first of an auto-fitting label's fonts its text fits in on one line; the last when none does. */
function fitted(g: CanvasRenderingContext2D, op: TextOp): TextOp {
  if (!op.fit?.length) return op;
  const fits = (f: FitFont) => {
    g.font = fontCss(f.fontName, f.px, f.weight, f.italic);
    return lineWidth(g, op.text) <= op.rect.w - op.insetX;
  };
  return { ...op, ...(op.fit.find(fits) ?? op.fit[op.fit.length - 1]) };
}

/**
 * A label's text as VGUI lays it out (`Label::ComputeAlignment`, `Label::Paint`, `TextImage::Paint`): lines
 * are as tall as the font's cell; the text is one block, placed by `textAlignment` and moved down by the
 * inset, whose lines start at its left unless it is centre-wrapped; and one line that is too long ends in dots.
 */
function drawText(g: CanvasRenderingContext2D, source: TextOp) {
  g.save();
  g.fontKerning = 'none';
  const op = fitted(g, source);
  clipTo(g, op.rect);
  g.font = fontCss(op.fontName, op.px, op.weight, op.italic);
  g.textBaseline = 'alphabetic';
  const room = Math.max(1, op.rect.w - op.insetX);
  const text = op.text.replace(/\\n/g, '\n');
  const lines = op.wrap
    ? wrapLines(g, text, room)
    : text.includes('\n')
      ? text.split('\n')
      : [ellipsized(g, text, room)];
  const edge = op.outline ? 1 : 0;
  const lh = Math.round(op.px) + (op.dropshadow ? 1 : 0) + edge * 2;
  const widths = lines.map((l) => lineWidth(g, l) + edge * 2 * l.length);
  const block = op.wrap ? room : Math.min(room, Math.max(...widths));
  let left = op.rect.x + op.insetX;
  if (op.align === 'center') left = op.rect.x + Math.trunc((op.rect.w - block) / 2);
  else if (op.align === 'right') left = op.rect.x + op.rect.w - block - op.insetX;
  let top = op.rect.y + op.insetY;
  if (op.valign === 'middle') top += Math.trunc((op.rect.h - lines.length * lh) / 2);
  else if (op.valign === 'bottom') top += op.rect.h - lines.length * lh;
  const rise = Math.round(baselineOf(op.fontName, op.px)) + edge;
  const alpha = op.color.a / 255;

  lines.forEach((line, i) => {
    const x = (op.centerWrap ? left + Math.trunc((room - widths[i]) / 2) : left) + edge;
    const y = top + i * lh + rise;
    const glyphs: [string, number][] = [];
    if (SHAPED.test(line)) glyphs.push([line, x]);
    else {
      let at = x;
      for (const ch of line) {
        if (ch !== ' ') glyphs.push([ch, at]);
        at += advance(g, ch) + edge * 2;
      }
    }
    if (op.dropshadow) {
      g.fillStyle = `rgba(0,0,0,${alpha})`;
      for (const [ch, at] of glyphs) g.fillText(ch, at + 1, y + 1);
    }
    if (op.outline) {
      g.lineJoin = 'round';
      g.lineWidth = 2;
      g.strokeStyle = `rgba(0,0,0,${alpha})`;
      for (const [ch, at] of glyphs) g.strokeText(ch, at, y);
    }
    g.fillStyle = rgbaCss(op.color);
    for (const [ch, at] of glyphs) g.fillText(ch, at, y);
    if (op.underline) g.fillRect(x, y + Math.max(1, op.px / 14), widths[i], Math.max(1, op.px / 14));
  });
  g.restore();
}

/** Draw a border definition (used by scene painting and by the scheme's border swatches). */
export function drawBorder(g: CanvasRenderingContext2D, op: BorderOp) {
  const { x, y, w, h } = op.rect;
  const sides = [
    ['left', op.border.left, op.colors.left],
    ['right', op.border.right, op.colors.right],
    ['top', op.border.top, op.colors.top],
    ['bottom', op.border.bottom, op.colors.bottom],
  ] as const;
  for (const [side, layers, colors] of sides) {
    layers.forEach((layer, i) => {
      const c = colors[i];
      if (!c || c.a === 0) return;
      g.fillStyle = rgbaCss(c);
      const [s, e] = layer.offset;
      switch (side) {
        case 'left':
          g.fillRect(x + i, y + s, 1, h - s - e);
          break;
        case 'right':
          g.fillRect(x + w - 1 - i, y + s, 1, h - s - e);
          break;
        case 'top':
          g.fillRect(x + s, y + i, w - s - e, 1);
          break;
        case 'bottom':
          g.fillRect(x + s, y + h - 1 - i, w - s - e, 1);
          break;
      }
    });
  }
}

const tintCache = new WeakMap<ImageBitmap, Map<string, HTMLCanvasElement | OffscreenCanvas>>();

function tinted(img: ImageBitmap, tint: Rgba): CanvasImageSource {
  const key = `${tint.r},${tint.g},${tint.b},${tint.a}`;
  let per = tintCache.get(img);
  if (!per) tintCache.set(img, (per = new Map()));
  const hit = per.get(key);
  if (hit) return hit;
  const c = new OffscreenCanvas(img.width, img.height);
  const cg = c.getContext('2d')!;
  cg.drawImage(img, 0, 0);
  cg.globalCompositeOperation = 'multiply';
  cg.fillStyle = `rgb(${tint.r},${tint.g},${tint.b})`;
  cg.fillRect(0, 0, c.width, c.height);
  cg.globalCompositeOperation = 'destination-in';
  cg.drawImage(img, 0, 0);
  per.set(key, c);
  return c;
}

/**
 * The Source engine's "missing texture": a magenta/black checkerboard. Shown for
 * any texture the project (or the imported game files) cannot supply, so a
 * missing file is unmissable instead of silently blank.
 */
let checker: CanvasPattern | null = null;
function checkerPattern(g: CanvasRenderingContext2D): CanvasPattern | null {
  if (checker) return checker;
  const c = new OffscreenCanvas(2, 2);
  const cg = c.getContext('2d');
  if (!cg) return null;
  cg.fillStyle = '#ff00ff';
  cg.fillRect(0, 0, 2, 2);
  cg.fillStyle = '#000';
  cg.fillRect(0, 0, 1, 1);
  cg.fillRect(1, 1, 1, 1);
  checker = g.createPattern(c, 'repeat');
  return checker;
}

function missingTexture(g: CanvasRenderingContext2D, r: ImageOp['rect']) {
  const pattern = checkerPattern(g);
  if (!pattern) return;
  const cell = Math.max(2, Math.min(16, Math.round(Math.min(r.w, r.h) / 4)));
  pattern.setTransform(new DOMMatrix().translate(r.x, r.y).scale(cell));
  g.save();
  g.fillStyle = pattern;
  g.imageSmoothingEnabled = false;
  g.fillRect(r.x, r.y, r.w, r.h);
  g.restore();
}

/** The share of an item's square picture its panels show, about the middle (`image_inventory_size`: 128x82). */
const ITEM_BAND = 82 / 128;

function drawImage(g: CanvasRenderingContext2D, op: ImageOp, images: ImageStore, hideMissing = false) {
  const tex = images.get(op.path);
  if (tex === undefined) return; // still loading: draw nothing this frame
  if (tex === null) {
    if (!hideMissing) missingTexture(g, op.rect);
    return;
  }
  const { x, w } = op.rect;
  const frac = op.clipX === undefined ? 1 : Math.max(0, Math.min(1, op.clipX));
  if (frac <= 0) return;
  // A vertical fill shows the bottom `fy` of the texture in the bottom `fy` of the panel.
  const fy = op.clipY === undefined ? 1 : Math.max(0, Math.min(1, op.clipY));
  if (fy <= 0) return;
  const y = op.rect.y + op.rect.h * (1 - fy);
  const h = op.rect.h * fy;
  const img = tex.bitmap;
  const src = op.tint ? tinted(img, op.tint) : img;
  g.save();
  g.imageSmoothingEnabled = true;
  // Multiplied in: the panel's own fade (animations, `alpha`) is already on the context.
  g.globalAlpha *= tex.alpha * (op.tint && op.tint.a < 255 ? op.tint.a / 255 : 1);
  if (tex.additive) g.globalCompositeOperation = 'lighter';
  if (op.pie !== undefined && op.pie < 1) {
    const cx = x + w / 2;
    const cy = y + h / 2;
    g.beginPath();
    g.moveTo(cx, cy);
    g.arc(cx, cy, w + h, -Math.PI / 2, -Math.PI / 2 + Math.max(0, op.pie) * Math.PI * 2);
    g.closePath();
    g.clip();
  }
  if (op.nine) {
    // ScalableImageBorder: corners at their own size, edges and centre stretched.
    const [sw, sh] = op.nine.src;
    const [dw0, dh0] = op.nine.draw;
    const dw = Math.min(dw0, w / 2);
    const dh = Math.min(dh0, h / 2);
    // Corners are in the texture's own pixels; its bitmap may be finer.
    const kx = img.width / tex.width;
    const ky = img.height / tex.height;
    const xs = [0, sw, tex.width - sw, tex.width].map((v) => v * kx);
    const ys = [0, sh, tex.height - sh, tex.height].map((v) => v * ky);
    const xd = [x, x + dw, x + w - dw, x + w];
    const yd = [y, y + dh, y + h - dh, y + h];
    for (let r = 0; r < 3; r++) {
      for (let c = 0; c < 3; c++) {
        // Corners that take the whole texture leave its middle line to stretch between them.
        const sW = Math.max(xs[c + 1] - xs[c], c === 1 ? 1 : 0);
        const sH = Math.max(ys[r + 1] - ys[r], r === 1 ? 1 : 0);
        const dW = xd[c + 1] - xd[c];
        const dH = yd[r + 1] - yd[r];
        if (sW > 0 && sH > 0 && dW > 0 && dH > 0)
          g.drawImage(src, Math.min(xs[c], img.width - sW), Math.min(ys[r], img.height - sH), sW, sH, xd[c], yd[r], dW, dH);
      }
    }
  } else if (op.tile) {
    // `tileImage`: the texture at its own size, repeated over the panel (`ImagePanel::PaintBackground`).
    const pattern = g.createPattern(src, op.tile === 'x' ? 'repeat-x' : op.tile === 'y' ? 'repeat-y' : 'repeat');
    if (pattern) {
      pattern.setTransform(new DOMMatrix().translate(x, y).scale(tex.width / img.width, tex.height / img.height));
      g.fillStyle = pattern;
      g.fillRect(x, y, w, h);
    }
  } else if (op.native) {
    // Natural size, anchored top-left, clipped to the panel — an ImagePanel without `scaleImage`.
    g.beginPath();
    g.rect(x, y, w, h);
    g.clip();
    g.drawImage(src, 0, 0, img.width * frac, img.height, x, op.rect.y, tex.width * frac, tex.height);
  } else if (op.tail) {
    const [tip, low, high] = op.tail;
    g.beginPath();
    g.moveTo(tip.x, tip.y);
    g.lineTo(low.x, low.y);
    g.lineTo(high.x, high.y);
    g.closePath();
    g.clip();
    // The left edge runs from `high` down to `low`; its middle goes across to the tip.
    const down = { x: low.x - high.x, y: low.y - high.y };
    g.transform(tip.x - high.x - down.x / 2, tip.y - high.y - down.y / 2, down.x, down.y, high.x, high.y);
    g.drawImage(src, 0, 0, 1, 1);
  } else if (op.item) {
    // The picture's middle band fills the panel's height; what is left over at its sides is cut off.
    g.beginPath();
    g.rect(x, y, w, h);
    g.clip();
    const side = h / ITEM_BAND;
    g.drawImage(src, x + (w - side) / 2, y + (h - side) / 2, side, side);
  } else if (op.angle) {
    g.translate(x + w / 2, y + h / 2);
    g.rotate((op.angle * Math.PI) / 180);
    g.drawImage(src, -w / 2, -h / 2, w, h);
  } else if (op.rotate) {
    const quarter = op.rotate !== 3;
    g.translate(x + w / 2, y + h / 2);
    g.rotate(op.rotate === 1 ? -Math.PI / 2 : op.rotate === 2 ? Math.PI / 2 : Math.PI);
    const dw = quarter ? h : w;
    const dh = quarter ? w : h;
    g.drawImage(src, -dw / 2, -dh / 2, dw, dh);
  } else {
    const sy = img.height * (1 - fy);
    g.drawImage(src, 0, sy, img.width * frac, img.height - sy, x, y, w * frac, h);
  }
  g.restore();
}

function drawDynamic(g: CanvasRenderingContext2D, r: ImageOp['rect'], label: string) {
  g.save();
  g.fillStyle = 'rgba(255,255,255,0.04)';
  g.fillRect(r.x, r.y, r.w, r.h);
  g.strokeStyle = 'rgba(255,255,255,0.35)';
  g.setLineDash([3, 3]);
  g.strokeRect(r.x + 0.5, r.y + 0.5, Math.max(0, r.w - 1), Math.max(0, r.h - 1));
  if (r.w > 30 && r.h > 12) {
    clipTo(g, r);
    g.setLineDash([]);
    g.font = '10px ui-monospace, Menlo, Consolas, monospace';
    g.textBaseline = 'middle';
    g.textAlign = 'center';
    g.fillStyle = 'rgba(255,255,255,0.55)';
    g.fillText(label, r.x + r.w / 2, r.y + r.h / 2);
  }
  g.restore();
}

function drawOp(g: CanvasRenderingContext2D, op: DrawOp, opts: PaintOptions) {
  switch (op.t) {
    case 'rect':
      g.fillStyle = rgbaCss(op.fill);
      if (op.radius > 0) {
        roundRect(g, op.rect.x, op.rect.y, op.rect.w, op.rect.h, op.radius);
        g.fill();
      } else g.fillRect(op.rect.x, op.rect.y, op.rect.w, op.rect.h);
      break;
    case 'border':
      drawBorder(g, op);
      break;
    case 'text':
      drawText(g, op);
      break;
    case 'image':
      drawImage(g, op, opts.images, opts.hideMissing);
      break;
    case 'dynamic':
      drawDynamic(g, op.rect, op.label);
      break;
    case 'outline':
      g.save();
      g.strokeStyle = rgbaCss(op.color);
      if (op.dashed) g.setLineDash([3, 3]);
      g.strokeRect(op.rect.x + 0.5, op.rect.y + 0.5, Math.max(0, op.rect.w - 1), Math.max(0, op.rect.h - 1));
      g.restore();
      break;
  }
}

function skipped(node: PanelNode, op: DrawOp, opts: PaintOptions): boolean {
  return op.t === 'dynamic' && (opts.skipDynamic?.(node) ?? false);
}

export function paintScene(g: CanvasRenderingContext2D, scene: Scene, opts: PaintOptions): void {
  for (const node of scene.nodes) {
    if (!node.shown) continue;
    const outer = g.globalAlpha;
    if (node.alpha !== undefined) g.globalAlpha = outer * node.alpha;
    if (node.clip) {
      g.save();
      g.beginPath();
      g.rect(node.clip.x, node.clip.y, node.clip.w, node.clip.h);
      g.clip();
      for (const op of node.ops) if (!skipped(node, op, opts)) drawOp(g, op, opts);
      g.restore();
    } else {
      for (const op of node.ops) if (!skipped(node, op, opts)) drawOp(g, op, opts);
    }
    g.globalAlpha = outer;
    if (opts.showBounds) {
      g.save();
      g.strokeStyle = 'rgba(120,200,255,0.35)';
      g.lineWidth = 1;
      g.strokeRect(node.rect.x + 0.5, node.rect.y + 0.5, Math.max(0, node.rect.w - 1), Math.max(0, node.rect.h - 1));
      g.restore();
    }
  }
}

/** A measurement the inspector asks the preview to draw for the property being edited. */
export interface GuideSpec {
  node: PanelNode;
  parent: PanelNode['rect'];
  key: 'xpos' | 'ypos' | 'wide' | 'tall';
  /** How the value is anchored: from the start, the end (`r`) or the centre (`c`). */
  align: 'start' | 'end' | 'center';
}

export interface OverlayOptions {
  guide?: GuideSpec;
  selected?: PanelNode;
  /** The rest of a multi-selection (the inspected panel is `selected`). */
  alsoSelected?: readonly PanelNode[];
  /** Members of the block open in the Blocks panel. */
  blockMembers?: readonly PanelNode[];
  /** A selection box being dragged, in scene pixels. */
  marquee?: {
    x: number;
    y: number;
    w: number;
    h: number;
  };
  hover?: PanelNode;
  /** Scene pixels per CSS pixel, so handles keep a constant on-screen size. */
  pxPerCss: number;
}

export const HANDLE_SIZE_CSS = 8;

export type HandleId = 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';

export function handlePoints(r: PanelNode['rect']): Record<HandleId, [number, number]> {
  const cx = r.x + r.w / 2;
  const cy = r.y + r.h / 2;
  return {
    nw: [r.x, r.y],
    n: [cx, r.y],
    ne: [r.x + r.w, r.y],
    e: [r.x + r.w, cy],
    se: [r.x + r.w, r.y + r.h],
    s: [cx, r.y + r.h],
    sw: [r.x, r.y + r.h],
    w: [r.x, cy],
  };
}

function guideLabel(g: CanvasRenderingContext2D, text: string, x: number, y: number, k: number) {
  g.save();
  g.font = `${11 * k}px ui-monospace, Menlo, Consolas, monospace`;
  const w = g.measureText(text).width + 8 * k;
  const h = 16 * k;
  g.fillStyle = 'rgb(255,140,40)';
  g.fillRect(x - w / 2, y - h / 2, w, h);
  g.fillStyle = 'rgb(20,10,0)';
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.fillText(text, x, y + k * 0.5);
  g.restore();
}

function paintGuide(g: CanvasRenderingContext2D, guide: GuideSpec, k: number) {
  const { node, parent, key, align } = guide;
  const r = node.rect;
  g.save();
  g.strokeStyle = 'rgb(255,140,40)';
  g.fillStyle = 'rgb(255,140,40)';
  g.lineWidth = k;
  // The reference frame the value is measured against.
  g.setLineDash([2 * k, 3 * k]);
  g.globalAlpha = 0.6;
  g.strokeRect(parent.x, parent.y, parent.w, parent.h);
  g.globalAlpha = 1;
  g.setLineDash([]);
  const line = (x1: number, y1: number, x2: number, y2: number) => {
    g.beginPath();
    g.moveTo(x1, y1);
    g.lineTo(x2, y2);
    g.stroke();
  };
  const cap = 4 * k;
  if (key === 'xpos') {
    const y = r.y + r.h / 2;
    const x0 =
      align === 'end' ? parent.x + parent.w : align === 'center' ? parent.x + Math.trunc(parent.w / 2) : parent.x;
    line(x0, y, r.x, y);
    line(x0, y - cap, x0, y + cap);
    line(r.x, y - cap, r.x, y + cap);
    guideLabel(g, `${Math.round(Math.abs(r.x - x0))} px`, (x0 + r.x) / 2, y, k);
  } else if (key === 'ypos') {
    const x = r.x + r.w / 2;
    const y0 =
      align === 'end' ? parent.y + parent.h : align === 'center' ? parent.y + Math.trunc(parent.h / 2) : parent.y;
    line(x, y0, x, r.y);
    line(x - cap, y0, x + cap, y0);
    line(x - cap, r.y, x + cap, r.y);
    guideLabel(g, `${Math.round(Math.abs(r.y - y0))} px`, x, (y0 + r.y) / 2, k);
  } else if (key === 'wide') {
    const y = r.y + r.h + 8 * k;
    line(r.x, y, r.x + r.w, y);
    line(r.x, y - cap, r.x, y + cap);
    line(r.x + r.w, y - cap, r.x + r.w, y + cap);
    guideLabel(g, `${Math.round(r.w)} px`, r.x + r.w / 2, y + 10 * k, k);
  } else {
    const x = r.x + r.w + 8 * k;
    line(x, r.y, x, r.y + r.h);
    line(x - cap, r.y, x + cap, r.y);
    line(x - cap, r.y + r.h, x + cap, r.y + r.h);
    guideLabel(g, `${Math.round(r.h)} px`, x + 24 * k, r.y + r.h / 2, k);
  }
  g.restore();
}

export function paintOverlay(g: CanvasRenderingContext2D, o: OverlayOptions): void {
  const k = o.pxPerCss;
  if (o.guide) paintGuide(g, o.guide, k);
  if (o.blockMembers?.length) {
    g.save();
    g.strokeStyle = 'rgba(90,170,255,0.95)';
    g.lineWidth = 1.5 * k;
    g.setLineDash([6 * k, 3 * k]);
    for (const n of o.blockMembers) g.strokeRect(n.rect.x, n.rect.y, n.rect.w, n.rect.h);
    g.restore();
  }
  if (o.alsoSelected?.length) {
    g.save();
    g.strokeStyle = 'rgb(255,140,40)';
    g.lineWidth = 1.5 * k;
    for (const n of o.alsoSelected) g.strokeRect(n.rect.x, n.rect.y, n.rect.w, n.rect.h);
    g.restore();
  }
  if (o.marquee) {
    const m = o.marquee;
    g.save();
    g.fillStyle = 'rgba(255,140,40,0.12)';
    g.strokeStyle = 'rgb(255,140,40)';
    g.lineWidth = k;
    g.setLineDash([4 * k, 3 * k]);
    g.fillRect(m.x, m.y, m.w, m.h);
    g.strokeRect(m.x, m.y, m.w, m.h);
    g.restore();
  }
  if (o.hover && o.hover !== o.selected) {
    const r = o.hover.rect;
    g.save();
    g.strokeStyle = 'rgba(255,255,255,0.9)';
    g.lineWidth = k;
    g.setLineDash([4 * k, 3 * k]);
    g.strokeRect(r.x, r.y, r.w, r.h);
    g.restore();
  }
  if (o.selected) {
    const r = o.selected.rect;
    g.save();
    g.strokeStyle = 'rgb(255,140,40)';
    g.lineWidth = 2 * k;
    g.strokeRect(r.x, r.y, r.w, r.h);
    g.fillStyle = '#fff';
    const s = HANDLE_SIZE_CSS * k;
    for (const [px, py] of Object.values(handlePoints(r))) {
      g.fillRect(px - s / 2, py - s / 2, s, s);
      g.strokeRect(px - s / 2, py - s / 2, s, s);
    }
    g.restore();
  }
}

/** Handle under a point (scene pixels), for resize drags. */
export function hitHandle(r: PanelNode['rect'], x: number, y: number, pxPerCss: number): HandleId | undefined {
  const s = (HANDLE_SIZE_CSS * pxPerCss) / 2 + pxPerCss * 2;
  for (const [id, [px, py]] of Object.entries(handlePoints(r)) as [HandleId, [number, number]][]) {
    if (Math.abs(x - px) <= s && Math.abs(y - py) <= s) return id;
  }
  return undefined;
}
