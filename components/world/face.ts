/**
 * How a block's face is laid out (docs/world.md "Posts as tiles"): pure numbers, so the engine draws from them and the
 * tests can hold them. Every length is in page pixels on the face, which is the block less its inset.
 *
 * The type is sized for the reader, not for the block. `faceType` turns the world's reading scale (screen pixels per
 * page pixel where the reader reads, `engine.ts`) into a body size that renders at least the flat page's body size on
 * screen there. A block that holds less text than its post clamps the text with an ellipsis; it never shrinks it.
 */

/** The flat page's body size on screen, in CSS px: post text is 15px (`t-post`), so this keeps a pixel in hand. */
export const BODY = 16;
/** Each slab comes in this far from its neighbours on every side, so a post reads as its own tile. */
export const INSET = 6;
/** The corner radius of a tile's face and walls. */
export const RADIUS = 8;

export interface FaceType {
  /** The body, and the author's name, in page px on the face. */
  body: number;
  /** The handle and time, in the page's mono, a step smaller as on the page (`t-meta` against `t-post`). */
  meta: number;
  /** Line height of the body. */
  line: number;
}

/** The type for a world whose reading scale is `scale`: never below the page's body size, and at most 2.25 times it. */
export function faceType(scale: number): FaceType {
  const s = Number.isFinite(scale) && scale > 0 ? scale : 1;
  const body = Math.round(Math.min(2.25 * BODY, Math.max(BODY, BODY / s)) * 2) / 2;
  return { body, meta: Math.round(body * 0.8 * 2) / 2, line: Math.round(body * 1.4) };
}

/** How far a slab comes in on each side: INSET, or less on a block too small to give that much. */
export function insetOf(w: number, h: number): number {
  return Math.min(INSET, w * 0.12, h * 0.12);
}

export interface FaceBlock {
  kind: string;
  w: number;
  h: number;
  body: string;
  image?: string;
}

export interface FaceLayout {
  /** `post`: author line, then the body. `row`: one line (or a few) beside the picture. `fill`: the picture alone. */
  mode: 'post' | 'row' | 'fill';
  pad: number;
  /** The picture's box at the start edge (x from the start edge), when there is one and it does not fill the face. */
  picture: { x: number; y: number; size: number; round: boolean } | null;
  /** The text column, from the start edge. */
  textX0: number;
  textX1: number;
  /** The first line's top and size: the name line of a post, or a row's line. */
  titleTop: number;
  titleSize: number;
  /** How many title lines a row may take. */
  titleLines: number;
  /** The body's first line top and how many lines fit; 0 when there is no body. */
  bodyTop: number;
  bodyRows: number;
}

/**
 * Lays out a face `fw` by `fh` for block `b` with type `t`.
 * - A picture block not much wider than tall is filled by its picture.
 * - A block with body text and room for the author line and one body line is a post: the picture is the avatar at
 *   the start edge, round, two body sizes across; the name in bold with the handle muted beside it; the body under the
 *   name at the body size, as many lines as fit.
 * - Anything else is a row: the picture in a square at the start edge (round when the row is short, as an avatar
 *   is), and the title beside it at the body size, or the face's height when the row is shorter than one line.
 */
export function faceLayout(b: FaceBlock, fw: number, fh: number, t: FaceType): FaceLayout {
  const pad = Math.min(14, Math.max(4, fh * 0.12));
  if (b.image && b.kind === 'media' && b.w / b.h < 3) {
    return {
      mode: 'fill',
      pad: 0,
      picture: null,
      textX0: 0,
      textX1: fw,
      titleTop: 0,
      titleSize: 0,
      titleLines: 0,
      bodyTop: 0,
      bodyRows: 0,
    };
  }
  const nameLine = t.body * 1.3;
  const post = !!b.body && fh >= 2 * pad + nameLine + t.line;
  if (post) {
    const size = b.image ? Math.min(2 * t.body, fh - 2 * pad) : 0;
    const textX0 = size ? pad + size + t.body * 0.6 : pad;
    const bodyTop = pad + nameLine + t.body * 0.15;
    const bodyRows = Math.max(0, Math.floor((fh - pad - bodyTop) / t.line));
    return {
      mode: 'post',
      pad,
      picture: size ? { x: pad, y: pad, size, round: true } : null,
      textX0,
      textX1: fw - pad,
      titleTop: pad,
      titleSize: t.body,
      titleLines: 1,
      bodyTop,
      bodyRows,
    };
  }
  const inner = Math.max(1, fh - 2 * pad);
  const size = b.image ? Math.min(inner, fw * 0.42) : 0;
  const titleSize = Math.min(t.body, inner / 1.2);
  const titleLines = Math.max(1, Math.floor(inner / (titleSize * 1.25)));
  return {
    mode: 'row',
    pad,
    picture: size ? { x: pad, y: (fh - size) / 2, size, round: fh < 140 } : null,
    textX0: size ? pad + size + pad : pad,
    textX1: fw - pad,
    titleTop: pad,
    titleSize,
    titleLines,
    bodyTop: 0,
    bodyRows: 0,
  };
}
