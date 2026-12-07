/**
 * How a block's face is laid out (docs/world.md "Readable first"): pure numbers, so the engine draws from them and the
 * tests can hold them. Every length is in page pixels on the face, which is the block less its inset.
 *
 * The type is sized for the reader, not for the block. `faceType` turns the world's reading scale (screen pixels per
 * page pixel where the nearest posts sit, `engine.ts`) into a body size that renders the flat page's body size on
 * screen there. A post's tile always shows its text (`fitFace`): where the reader's size leaves no room for the body
 * under the name, that tile's type steps down until it does, never below the page's own size; past that the body is
 * clamped with an ellipsis.
 */

/** The flat page's body size, in CSS px: post text is 15px (`t-post`). */
export const BODY = 15;
/**
 * On a touch screen the faces are set so their body renders at least the feed's reading size on screen where the posts
 * are read (17px, editions.css `.spine-item .t-post`), as legible as the flat post on a phone.
 */
export const BODY_TOUCH = 17;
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
  /** Set tight, for a tile with little room: a 1.2 line, the name line as tall, and less padding. */
  tight?: boolean;
}

/**
 * The type for a world whose reading scale is `scale`, for a body of `body` px on screen there (`BODY`, or `BODY_TOUCH`
 * on a touch screen), in half pixels rounded up: never below that size, and at most 2.4 times it.
 */
export function faceType(scale: number, body = BODY): FaceType {
  const s = Number.isFinite(scale) && scale > 0 ? scale : 1;
  return typeAt(Math.ceil(Math.min(2.4 * body, Math.max(body, body / s)) * 2 - 1e-6) / 2);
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
  /** The block's own picture: a post's photo, a story's thumbnail. */
  image?: string;
  /** Its author's avatar. */
  avatar?: string;
  /** How many lines the page sets its body on. */
  lines?: number;
}

export interface FaceLayout {
  /** `post`: author line, then the body. `row`: one line (or a few) beside the picture. `fill`: the picture alone. */
  mode: 'post' | 'row' | 'fill';
  pad: number;
  /**
   * The picture's box at the start edge (x from the start edge), when there is one and it does not fill the face:
   * the author's avatar, round, or the block's own picture, drawn in its own shape inside the box.
   */
  picture: { x: number; y: number; size: number; round: boolean; src: 'avatar' | 'image' } | null;
  /** A post's own photo goes under its body, in the text column, in its own shape (the avatar is in the author line). */
  photo: boolean;
  /** The text column, from the start edge. */
  textX0: number;
  textX1: number;
  /** The first line's top, size and line height: the name line of a post, or a row's line. */
  titleTop: number;
  titleSize: number;
  titleLine: number;
  /** How many title lines a row may take. */
  titleLines: number;
  /** The body's first line top and how many lines it may take; 0 when there is no body. */
  bodyTop: number;
  bodyRows: number;
}

/**
 * Lays out a face `fw` by `fh` for block `b` with type `t`.
 * - A picture block not much wider than tall is filled by its picture.
 * - A block with body text and room for the author line and one body line is a post: the author's avatar round at
 *   the start edge, two body sizes across (or, with no avatar, the block's own picture there in its own shape); the
 *   name in bold with the handle muted beside it; the body under the name at the body size, as many lines as fit. A
 *   post with an avatar and a photo of its own shows the photo under the body, keeping at least 40% of the face (and
 *   two lines' height) for it, and fewer body lines.
 * - Anything else is a row: the picture in a square at the start edge (round only for an avatar), and the title beside
 *   it at the body size. A row shorter than two lines is one line with almost no padding (3px) and a tight line
 *   (1.05), so a person's name in a short row is as large as the row allows.
 */
export function faceLayout(b: FaceBlock, fw: number, fh: number, t: FaceType): FaceLayout {
  const picture = b.image ?? b.avatar;
  if (picture && b.kind === 'media' && b.w / b.h < 3) {
    return {
      mode: 'fill',
      pad: 0,
      picture: null,
      photo: false,
      textX0: 0,
      textX1: fw,
      titleTop: 0,
      titleSize: 0,
      titleLine: 0,
      titleLines: 0,
      bodyTop: 0,
      bodyRows: 0,
    };
  }
  const pad = t.tight ? Math.min(4, Math.max(2, fh * 0.06)) : Math.min(14, Math.max(4, fh * 0.1));
  const nameLine = t.body * (t.tight ? 1.2 : 1.3);
  if (b.body && fh >= 2 * pad + nameLine + t.line) {
    const src = b.avatar ? 'avatar' : b.image ? 'image' : null;
    const size = src ? Math.min(2 * t.body, fh - 2 * pad) : 0;
    const textX0 = size ? pad + size + t.body * 0.6 : pad;
    const bodyTop = pad + nameLine + (t.tight ? 0 : t.body * 0.1);
    let bodyRows = Math.max(0, Math.floor((fh - pad - bodyTop) / t.line));
    const room = fh - pad - bodyTop;
    const photoMin = Math.max(fh * 0.4, 2 * t.line);
    const photo = !!(b.avatar && b.image) && room >= photoMin + t.body * 0.4;
    if (photo) bodyRows = Math.max(0, Math.min(bodyRows, Math.floor((room - photoMin - t.body * 0.4) / t.line)));
    return {
      mode: 'post',
      pad,
      picture: src ? { x: pad, y: pad, size, round: src === 'avatar', src } : null,
      photo,
      textX0,
      textX1: fw - pad,
      titleTop: pad,
      titleSize: t.body,
      titleLine: nameLine,
      titleLines: 1,
      bodyTop,
      bodyRows,
    };
  }
  const oneLine = fh - 6 < 2 * t.body * 1.25;
  const rowPad = oneLine ? Math.min(3, fh * 0.08) : pad;
  const inner = Math.max(1, fh - 2 * rowPad);
  const titleSize = oneLine ? Math.min(t.body, inner / 1.05) : t.body;
  const titleLine = oneLine ? titleSize * 1.05 : titleSize * 1.25;
  const src = b.avatar ? 'avatar' : b.image ? 'image' : null;
  const size = src ? Math.min(inner, fw * 0.42) : 0;
  return {
    mode: 'row',
    pad: rowPad,
    picture: src ? { x: rowPad, y: (fh - size) / 2, size, round: src === 'avatar', src } : null,
    photo: false,
    textX0: size ? rowPad + size + Math.max(rowPad, t.body * 0.4) : Math.max(rowPad, t.body * 0.4),
    textX1: fw - Math.max(rowPad, t.body * 0.4),
    titleTop: rowPad,
    titleSize,
    titleLine,
    titleLines: oneLine ? 1 : Math.max(1, Math.floor(inner / titleLine)),
    bodyTop: 0,
    bodyRows: 0,
  };
}

/** A face's type at body size `body`: the meta a step smaller, the line 1.3 times the size (1.2 when `tight`). */
export function typeAt(body: number, tight = false): FaceType {
  return { body, meta: Math.round(body * 0.8 * 2) / 2, line: Math.round(body * (tight ? 1.2 : 1.3)), ...(tight ? { tight } : {}) };
}

/**
 * The type and layout for one face. A post's tile shows its name line and its first body line, and its first two when
 * the page sets the body on two or more (`lines`): from the reader's type `t` the size steps down half a pixel at a
 * time, each size tried set as usual and then tight, until they fit, never below the page's own size (`BODY`). A tile
 * too small even for that keeps the most body lines it can at the page's size. Anything but a post takes `t` as it is.
 */
export function fitFace(b: FaceBlock, fw: number, fh: number, t: FaceType): { type: FaceType; layout: FaceLayout } {
  const first = { type: t, layout: faceLayout(b, fw, fh, t) };
  const post = !!b.body && !(b.kind === 'media' && (b.image ?? b.avatar) && b.w / b.h < 3);
  if (!post) return first;
  const need = Math.min(2, Math.max(1, b.lines ?? 1));
  const fits = (l: FaceLayout) => l.mode === 'post' && l.bodyRows >= need;
  if (fits(first.layout)) return first;
  let best = first;
  const rows = (l: FaceLayout) => (l.mode === 'post' ? l.bodyRows : -1);
  for (let body = t.body; body >= BODY - 1e-6; body -= 0.5) {
    for (const tight of [false, true]) {
      const type = typeAt(body, tight);
      const layout = faceLayout(b, fw, fh, type);
      if (fits(layout)) return { type, layout };
      if (rows(layout) > rows(best.layout)) best = { type, layout };
    }
  }
  return best;
}
