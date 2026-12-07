/**
 * Where each atlas region sits on the two engraved plates (Gray's Anatomy, 1918, figs. 726 and 727), in the plates' own
 * pixel coordinates. Pure data, so the atlas chart, the region plates and the tests share one table. Region boundaries
 * here are approximate and for orientation only; the pages say so.
 *
 * The lateral plate does not show the cerebellum, which lies below the occipital and temporal lobes: its mark is drawn
 * under the engraving (`below`), and the chart labels it as not shown in that view.
 */
import type { RegionId } from '@/lib/deeplink/site';

export type PlateView = 'lateral' | 'medial';

export interface PlateGeometry {
  src: string;
  /** Width of the frame, and of the engraving, in plate pixels. */
  w: number;
  /** Height of the frame: the engraving plus room below it for a structure the plate does not draw. */
  h: number;
  /** Height of the engraving itself. */
  imgH: number;
}

export const PLATES: Readonly<Record<PlateView, PlateGeometry>> = {
  lateral: { src: '/deeplink/plate-lateral.webp', w: 700, h: 470, imgH: 405 },
  medial: { src: '/deeplink/plate-medial.webp', w: 500, h: 335, imgH: 291 },
};

/** Side of the pin on which its place name is set. */
export type LabelSide = 'above' | 'below' | 'start' | 'end';

export interface RegionMark {
  view: PlateView;
  /** The pin, in plate pixels. */
  x: number;
  y: number;
  side: LabelSide;
  /** The region's outline: an ellipse in plate pixels, rotated clockwise by `rot` degrees. */
  cx: number;
  cy: number;
  rx: number;
  ry: number;
  rot: number;
  /** Deep structures are drawn dashed, and tagged "deep" in words. */
  deep: boolean;
  /** Under the engraving: the plate does not draw it. */
  below: boolean;
}

export const REGION_MARKS: Readonly<Record<RegionId, RegionMark>> = {
  prefrontal: { view: 'lateral', x: 130, y: 210, side: 'below', cx: 180, cy: 140, rx: 135, ry: 100, rot: -8, deep: false, below: false },
  motor: { view: 'lateral', x: 340, y: 40, side: 'start', cx: 345, cy: 125, rx: 24, ry: 100, rot: 17, deep: false, below: false },
  somatosensory: { view: 'lateral', x: 440, y: 52, side: 'end', cx: 412, cy: 125, rx: 22, ry: 98, rot: 17, deep: false, below: false },
  visual: { view: 'lateral', x: 640, y: 215, side: 'below', cx: 615, cy: 255, rx: 72, ry: 88, rot: 0, deep: false, below: false },
  temporal: { view: 'lateral', x: 520, y: 365, side: 'end', cx: 370, cy: 320, rx: 190, ry: 62, rot: -8, deep: false, below: false },
  cerebellum: { view: 'lateral', x: 600, y: 440, side: 'start', cx: 600, cy: 440, rx: 88, ry: 22, rot: 0, deep: true, below: true },
  hippocampus: { view: 'medial', x: 262, y: 240, side: 'below', cx: 262, cy: 222, rx: 72, ry: 15, rot: 0, deep: true, below: false },
  thalamus: { view: 'medial', x: 248, y: 183, side: 'above', cx: 248, cy: 185, rx: 42, ry: 20, rot: 0, deep: true, below: false },
};

/** Pin numbers follow the tour order, so a plate's number is the same on the chart, the legend and the plate page. */
export const regionView = (id: RegionId): PlateView => REGION_MARKS[id].view;

const NUMERALS: ReadonlyArray<[number, string]> = [
  [10, 'X'],
  [9, 'IX'],
  [5, 'V'],
  [4, 'IV'],
  [1, 'I'],
];
/** Roman numerals for plate numbers (1 to 39). */
export function roman(n: number): string {
  let rest = n;
  let out = '';
  for (const [v, s] of NUMERALS) {
    while (rest >= v) {
      out += s;
      rest -= v;
    }
  }
  return out;
}
