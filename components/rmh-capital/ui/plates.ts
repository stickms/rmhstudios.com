/**
 * The pictures in `public/rmh-capital/plates/`: each is a WebP at two widths with the green duotone already in the
 * pixels (no tint in CSS). Sources, licences and suggested alt texts: `public/rmh-capital/plates/CREDITS.md`.
 * A picture has one place on the site (a business's picture is on its stack item and on its own page, and nowhere
 * else): `__tests__/plates.test.ts` holds that.
 * `w` and `h` are the larger file's pixels; `widths` are the two files, smaller first.
 */
export interface PlateFile {
  widths: readonly [number, number];
  w: number;
  h: number;
}

export const PLATES = {
  'photo-opening': { widths: [512, 1024], w: 1024, h: 576 },
  'photo-firm': { widths: [512, 1024], w: 1024, h: 576 },
  'photo-careers': { widths: [512, 1024], w: 1024, h: 576 },
  'gen-venture-capital': { widths: [512, 1024], w: 1024, h: 576 },
  'gen-corporate-banking': { widths: [512, 1024], w: 1024, h: 576 },
  'gen-investment-banking': { widths: [512, 1024], w: 1024, h: 576 },
  'gen-markets': { widths: [512, 1024], w: 1024, h: 576 },
  'gen-management-consulting': { widths: [512, 1024], w: 1024, h: 576 },
  'gen-private-equity': { widths: [512, 1024], w: 1024, h: 576 },
  'office-los-angeles': { widths: [480, 960], w: 960, h: 960 },
  'office-chicago': { widths: [480, 960], w: 960, h: 960 },
  'office-new-york': { widths: [480, 960], w: 960, h: 960 },
  'office-london': { widths: [480, 960], w: 960, h: 995 },
  'office-zurich': { widths: [480, 960], w: 960, h: 953 },
  'office-tel-aviv': { widths: [480, 960], w: 960, h: 959 },
  'office-riyadh': { widths: [480, 960], w: 960, h: 960 },
  'office-dubai': { widths: [480, 960], w: 960, h: 960 },
  'office-singapore': { widths: [480, 960], w: 960, h: 964 },
  'office-hong-kong': { widths: [480, 960], w: 960, h: 967 },
  'office-shanghai': { widths: [480, 960], w: 960, h: 964 },
  'office-tokyo': { widths: [480, 960], w: 960, h: 960 },
  'history-florence': { widths: [700, 1400], w: 1400, h: 606 },
  'history-venice': { widths: [440, 800], w: 800, h: 1177 },
  'history-amsterdam': { widths: [600, 1100], w: 1100, h: 676 },
  'history-washington': { widths: [640, 1280], w: 1280, h: 1316 },
  'history-1999': { widths: [800, 1600], w: 1600, h: 740 },
  'history-2010': { widths: [640, 1280], w: 1280, h: 893 },
} as const satisfies Record<string, PlateFile>;

export type PlateName = keyof typeof PLATES;

export function plateSrc(name: PlateName, width: number): string {
  return `/rmh-capital/plates/${name}-${width}.webp`;
}
