/**
 * The photographs of Steve Jobs the microsite shows, at their final sizes (public/adaptive-intelligence/keynote, made by
 * `pnpm shelf:build` from that folder's images.recipes.json; every file has its row in the CREDITS.md beside it).
 * Plain data, no imports: the alt text and captions are written where they are shown, through `t()`.
 */

export type KeynotePhotoId =
  | 'memorial'
  | 'bitmap-1972'
  | 'bitmap-1984'
  | 'bitmap-2010'
  | 'gotfryd-1984'
  | 'macworld-2005'
  | 'joi-2007'
  | 'wwdc-2007'
  | 'talk-portrait-2008'
  | 'headshot-2010'
  | 'tablet-2010'
  | 'leopard-2008'
  | 'lasica-2007'
  | 'wraps-up-2007';

export type KeynotePhoto = {
  id: KeynotePhotoId;
  /** The widths written, smallest first; the file is `<id>-<w>.webp`, or `<id>.webp` when there is one. */
  widths: readonly number[];
  /** Intrinsic size at the largest width. */
  w: number;
  h: number;
  year: number;
  /** 1-bit Atkinson prints are scaled without smoothing. */
  bitmap?: boolean;
  /** Photographer and licence, as the credit line prints them (names are not translated). */
  credit: string;
};

const DIR = '/adaptive-intelligence/keynote';

export const PHOTOS: Record<KeynotePhotoId, KeynotePhoto> = {
  memorial: {
    id: 'memorial',
    widths: [600, 900],
    w: 900,
    h: 1200,
    year: 2006,
    credit: 'Albert Watson, used with permission',
  },
  'bitmap-1972': {
    id: 'bitmap-1972',
    widths: [560],
    w: 560,
    h: 700,
    year: 1972,
    bitmap: true,
    credit: 'Homestead High School yearbook, public domain',
  },
  'bitmap-1984': {
    id: 'bitmap-1984',
    widths: [560],
    w: 560,
    h: 700,
    year: 1984,
    bitmap: true,
    credit: 'Bernard Gotfryd, public domain',
  },
  'bitmap-2010': {
    id: 'bitmap-2010',
    widths: [560],
    w: 560,
    h: 700,
    year: 2010,
    bitmap: true,
    credit: 'Matthew Yohe, CC BY-SA 3.0',
  },
  'gotfryd-1984': {
    id: 'gotfryd-1984',
    widths: [480, 960],
    w: 960,
    h: 1200,
    year: 1984,
    credit: 'Bernard Gotfryd, public domain',
  },
  'macworld-2005': {
    id: 'macworld-2005',
    widths: [480, 960],
    w: 960,
    h: 1198,
    year: 2005,
    credit: 'mylerdude, CC BY 2.0',
  },
  'joi-2007': { id: 'joi-2007', widths: [480, 960], w: 960, h: 1200, year: 2007, credit: 'Joi Ito, CC BY 2.0' },
  'wwdc-2007': { id: 'wwdc-2007', widths: [480, 960], w: 960, h: 1200, year: 2007, credit: 'Acaben, CC BY-SA 2.0' },
  'talk-portrait-2008': {
    id: 'talk-portrait-2008',
    widths: [480, 960],
    w: 960,
    h: 1200,
    year: 2008,
    credit: 'Tom Coates, CC BY 2.0',
  },
  'headshot-2010': {
    id: 'headshot-2010',
    widths: [480, 960],
    w: 960,
    h: 1200,
    year: 2010,
    credit: 'Matthew Yohe, CC BY-SA 3.0',
  },
  'tablet-2010': {
    id: 'tablet-2010',
    widths: [480, 960],
    w: 960,
    h: 1200,
    year: 2010,
    credit: 'Matt Buchanan, CC BY 2.0',
  },
  'leopard-2008': {
    id: 'leopard-2008',
    widths: [640, 1280],
    w: 1280,
    h: 720,
    year: 2008,
    credit: 'Tom Coates, CC BY 2.0',
  },
  'lasica-2007': {
    id: 'lasica-2007',
    widths: [640, 1280],
    w: 1280,
    h: 720,
    year: 2007,
    credit: 'JD Lasica, CC BY 2.0',
  },
  'wraps-up-2007': {
    id: 'wraps-up-2007',
    widths: [640, 1280],
    w: 1280,
    h: 720,
    year: 2007,
    credit: 'Ben Stanfield, CC BY-SA 2.0',
  },
};

/** The file at one width (the only file when there is one width). */
export function photoSrc(p: KeynotePhoto, width: number): string {
  return p.widths.length === 1 ? `${DIR}/${p.id}.webp` : `${DIR}/${p.id}-${width}.webp`;
}

/** `src`, `srcSet`, `width` and `height` for an `<img>`. */
export function photoImg(id: KeynotePhotoId) {
  const p = PHOTOS[id];
  const largest = p.widths[p.widths.length - 1]!;
  return {
    src: photoSrc(p, largest),
    srcSet: p.widths.length > 1 ? p.widths.map((w) => `${photoSrc(p, w)} ${w}w`).join(', ') : undefined,
    width: p.w,
    height: p.h,
  };
}
