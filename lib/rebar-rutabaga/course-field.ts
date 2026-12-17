/**
 * Rebar & Rutabaga: the "field notes" of each course page (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Course"), as data. The words are in
 * `components/rebar-rutabaga/course-notes.ts` as literal `t()` calls; this file holds what is true and what is
 * computed: where the ingredient comes from (a point on the map), the months it belongs to, the pictures of its world
 * and the museum object beside it. Sources: `components/rebar-rutabaga/sources/course.md`.
 *
 * Pure and deterministic, so server and client agree. The one date-dependent fact (is it in its months today) is
 * `seasonNow`, fed the render date on the server and the reader's date on the client.
 */
import type { CourseId } from './course-ids';
import { PRODUCERS, type Producer } from './producers';

export interface LatLon {
  lat: number;
  lon: number;
}

/** Verkstadsgatan, Göteborg: the origin of the kitchen's map (`sweden-outline.ts`). */
export const HOUSE: LatLon = { lat: 57.7089, lon: 11.9746 };

/** Mean Earth radius (IUGG), km. */
const EARTH_KM = 6371.0088;
const rad = (d: number) => (d * Math.PI) / 180;

/** Great-circle distance in km by the haversine formula on a sphere of the mean Earth radius (error under 0.5 %). */
export function greatCircleKm(a: LatLon, b: LatLon): number {
  const dLat = rad(b.lat - a.lat);
  const dLon = rad(b.lon - a.lon);
  const h = Math.sin(dLat / 2) ** 2 + Math.cos(rad(a.lat)) * Math.cos(rad(b.lat)) * Math.sin(dLon / 2) ** 2;
  return 2 * EARTH_KM * Math.asin(Math.min(1, Math.sqrt(h)));
}

/** Initial great-circle bearing from `a` to `b`, degrees clockwise from north, 0 to 360. */
export function bearingDeg(a: LatLon, b: LatLon): number {
  const y = Math.sin(rad(b.lon - a.lon)) * Math.cos(rad(b.lat));
  const x = Math.cos(rad(a.lat)) * Math.sin(rad(b.lat)) - Math.sin(rad(a.lat)) * Math.cos(rad(b.lat)) * Math.cos(rad(b.lon - a.lon));
  return ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360;
}

/** The sixteen-point compass name of a bearing (N, NNE, NE ...), for a label. */
export function compass(deg: number): string {
  const names = ['N', 'NNE', 'NE', 'ENE', 'E', 'ESE', 'SE', 'SSE', 'S', 'SSW', 'SW', 'WSW', 'W', 'WNW', 'NW', 'NNW'];
  return names[Math.round((((deg % 360) + 360) % 360) / 22.5) % 16]!;
}

/** Kilometres along a meridian per degree of latitude (mean), for the gravel's distance to the cacao belt. */
export const KM_PER_DEGREE_LAT = 111.195;

/**
 * Whether `month` (1 to 12) is one of the ingredient's months, and if not, how many months until the next one.
 */
export function seasonNow(months: readonly number[], month: number): { inSeason: boolean; monthsUntil: number } {
  if (months.includes(month)) return { inSeason: true, monthsUntil: 0 };
  for (let k = 1; k <= 12; k++) {
    if (months.includes(((month - 1 + k) % 12) + 1)) return { inSeason: false, monthsUntil: k };
  }
  return { inSeason: false, monthsUntil: 12 };
}

/** One picture of a course's world: its file stem, its size at the small width, and whether it is cut out (alpha). */
export interface WorldPicture {
  name: string;
  w: number;
  h: number;
  /** A cut-out floats on its own alpha; everything else is masked to a blob by the page. */
  cut: boolean;
  /** Written at one width only (a small source). */
  single?: true;
  /** The small width it is written at, when not 320 (the large is twice it). */
  base?: number;
}

export interface MuseumObject {
  museum: 'met' | 'cleveland';
  /** The collection's own object page. */
  url: string;
  /** Small width and its height; the large file is twice the width. */
  w: number;
  h: number;
  cut: boolean;
}

export interface CourseField {
  /** The producer in `producers.ts` the distance is read from. */
  producer: Producer['id'];
  /** Where the ingredient starts: the place the copy names (a town, a park, or the middle of a province). */
  from: LatLon;
  /** The ingredient's months, 1 to 12. */
  months: readonly number[];
  pictures: readonly WorldPicture[];
  museum: MuseumObject;
}

const P = (name: string, w: number, h: number, cut = false, single = false): WorldPicture => (single ? { name, w, h, cut, single: true } : { name, w, h, cut });

export const COURSE_FIELD: Readonly<Record<CourseId, CourseField>> = {
  'birch-caviar': {
    producer: 'birch',
    from: { lat: 57.9303, lon: 12.5334 },
    months: [4],
    pictures: [P('birch', 320, 555, true), P('sturgeon', 320, 164), P('beetle', 320, 359, true), P('aurora', 320, 374), P('ice', 320, 300), P('spoon', 320, 1232, true)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/327551', w: 400, h: 534, cut: true },
  },
  'rye-espuma': {
    producer: 'rye',
    from: { lat: 58.25, lon: 13.35 },
    months: [9, 10],
    pictures: [P('bubbles', 320, 258), P('churn', 320, 328, true), P('nebula', 320, 387), P('windmill', 320, 328), P('stamp', 320, 286, true), P('churner', 320, 435)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/435809', w: 480, h: 354, cut: false },
  },
  'oyster-reverse': {
    producer: 'oyster',
    from: { lat: 58.6913, lon: 11.2525 },
    months: [10, 11, 12, 1, 2, 3, 4],
    pictures: [P('wave', 320, 284), P('jelly', 320, 222), P('oyster', 320, 291, true), P('nautilus', 320, 421, true), P('lighthouse', 320, 605), P('glint', 320, 178), P('plate', 320, 240, true)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/436636', w: 400, h: 524, cut: false },
  },
  'rutabaga-400': {
    producer: 'swede',
    from: { lat: 57.1056, lon: 12.2508 },
    months: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    pictures: [P('salt', 320, 303, true), P('astrolabe', 320, 427, true), P('ox', 320, 213, true), P('saltcellar', 320, 253, true), P('flare', 320, 540), P('calendar', 320, 480)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/50327', w: 400, h: 300, cut: true },
  },
  'cod-nitro': {
    producer: 'cod',
    from: { lat: 57.7089, lon: 11.9443 },
    months: [1, 2, 3, 4, 5],
    pictures: [P('cod', 320, 139, true), P('codcard', 320, 138), P('netsuke', 320, 213, true), P('netsuke2', 320, 213, true), P('pluto', 320, 324, false, true), P('gull', 320, 436, true)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/12747', w: 480, h: 324, cut: false },
  },
  'marrow-pearls': {
    producer: 'marrow',
    from: { lat: 57.056, lon: 12.54 },
    months: [8, 9],
    pictures: [P('lingon', 320, 515, true), P('flayed', 320, 369), P('lingonstudy', 320, 427), P('jujube', 320, 279, true), P('skeletons', 320, 292), P('mars', 320, 358)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/210295', w: 400, h: 182, cut: true },
  },
  'reindeer-smoke': {
    producer: 'reindeer',
    from: { lat: 67.05, lon: 17.55 },
    months: [9, 10, 11, 12],
    pictures: [P('reindeer', 320, 182), P('juniper', 320, 593, true), P('firemen', 320, 203), P('volcano', 320, 427), P('sled', 320, 236, true), P('agni', 320, 697, true), P('flamepot', 320, 367, true)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/409881', w: 360, h: 631, cut: false },
  },
  'cloudberry-frozen': {
    producer: 'cloud',
    from: { lat: 65.6, lon: 20.3 },
    months: [8, 9],
    pictures: [P('cloud', 320, 498, true), P('snow', 320, 304), P('seaice', 320, 192, false, true), P('goggles', 320, 250, true), P('sledge', 320, 216), P('aurora', 320, 549)],
    museum: { museum: 'cleveland', url: 'https://clevelandart.org/art/1942.1321', w: 480, h: 313, cut: false },
  },
  gravel: {
    producer: 'beer',
    from: { lat: 57.7089, lon: 11.9746 },
    months: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    pictures: [P('aerogel', 320, 296), P('mars', 320, 283), P('cacao', 320, 466, true), P('jasper', 320, 400, true), P('coffeepot', 320, 427, true), P('amethyst', 320, 322, true), P('service', 320, 240, true)],
    museum: { museum: 'met', url: 'https://www.metmuseum.org/art/collection/search/199382', w: 400, h: 468, cut: true },
  },
};

/**
 * The second pass (owner, 2026-12-17: "add background images, add foreground images, find more more more images"):
 * per course, three large toned pictures for the ground (`back`, 640 and 1280 wide), two paper or fabric scans that lie
 * under the words (`papers`, one 800 px greyscale file each, tinted by the field they lie on) and ten more pieces of
 * the course's world (`more`: cut-outs at 360 px, the rest at 320 and 640). Every one is in the folder's `CREDITS.md`.
 */
export interface CourseLayers {
  back: readonly WorldPicture[];
  papers: readonly [string, string];
  more: readonly WorldPicture[];
}
const B = (name: string, w: number, h: number): WorldPicture => ({ name, w, h, cut: false, base: 640 });
const C = (name: string, w: number, h: number): WorldPicture => ({ name, w, h, cut: true, single: true });

export const COURSE_LAYERS: Readonly<Record<CourseId, CourseLayers>> = {
  'birch-caviar': {
    back: [B('bg1', 640, 683), B('bg2', 640, 508), B('bg3', 640, 704)],
    papers: ['paper1', 'paper2'],
    more: [C('netsukeseal', 360, 240), C('bluebottle', 360, 540), C('snuffbook', 360, 215), P('skating', 320, 228), C('watch', 360, 336), P('kingfisher', 320, 569), C('bishop', 360, 590), C('fishhead', 360, 240), P('plovers', 320, 212), P('akabane', 320, 213)],
  },
  'rye-espuma': {
    back: [B('bg1', 640, 269), B('bg2', 640, 451), B('bg3', 640, 265)],
    papers: ['paper1', 'paper2'],
    more: [P('loaf', 320, 270), C('buttermold', 360, 443), P('sickle', 320, 541), P('soapboy', 320, 290), C('cow', 360, 250), C('clock', 360, 458), C('trumpet', 360, 270), P('whisk', 320, 621), P('harvest', 320, 254), P('breadprint', 320, 176)],
  },
  'oyster-reverse': {
    back: [B('bg1', 640, 446), B('bg2', 640, 372), B('bg3', 640, 477)],
    papers: ['paper1', 'paper2'],
    more: [C('oysterplate', 360, 270), C('crab', 360, 184), P('ship', 320, 421), P('seaweed', 320, 425), C('anchor', 360, 199), C('conch', 360, 540), C('nautcup', 360, 470), P('omori', 320, 221), P('stowing', 320, 203), C('horn', 360, 297)],
  },
  'rutabaga-400': {
    back: [B('bg1', 640, 375), B('bg2', 640, 416), B('bg3', 640, 501)],
    papers: ['paper1', 'paper2'],
    more: [P('scraper', 320, 369), P('wasp', 320, 216), P('vanitas', 320, 241), C('picklejar', 360, 480), P('rockcrystal', 320, 441), C('turnipdish', 360, 270), C('globetable', 360, 565), C('candlestick', 360, 451), C('tureen', 360, 330), P('digger', 320, 389)],
  },
  'cod-nitro': {
    back: [B('bg1', 640, 509), B('bg2', 640, 307), B('bg3', 640, 396)],
    papers: ['paper1', 'paper2'],
    more: [P('bass', 320, 213), C('bronzehook', 360, 360), C('lobstercup', 360, 415), C('sake', 360, 480), P('thermo', 320, 362), P('lobsterpots', 320, 170), C('hook', 360, 386), P('hucksters', 320, 247), C('riceserver', 360, 270), P('pipe', 320, 357)],
  },
  'marrow-pearls': {
    back: [B('bg1', 640, 945), B('bg2', 640, 393), B('bg3', 640, 406)],
    papers: ['paper1', 'paper2'],
    more: [P('skull', 320, 435), C('cowamulet', 360, 298), C('bonecarving', 360, 480), C('dragonjar', 360, 421), C('redring', 360, 372), C('marrowspoon', 360, 110), C('berrybowl', 360, 288), P('cherrygirl', 320, 377), P('cowcalf', 320, 213), C('bracelet', 360, 284)],
  },
  'reindeer-smoke': {
    back: [B('bg1', 640, 528), B('bg2', 640, 295), B('bg3', 640, 480)],
    papers: ['paper1', 'paper2'],
    more: [P('deermandala', 320, 558), P('eskimosled', 320, 192), C('sheath', 360, 480), P('wolf', 320, 222), C('firescreen', 360, 448), P('prairie', 320, 231), C('toysled', 360, 195), P('daruma', 320, 454), C('sheath2', 360, 257), P('snowtree', 320, 383)],
  },
  'cloudberry-frozen': {
    back: [B('bg1', 640, 342), B('bg2', 640, 467), B('bg3', 640, 766)],
    papers: ['paper1', 'paper2'],
    more: [C('skates', 360, 162), C('icecream', 360, 242), P('polarbear', 320, 248), C('jampots', 360, 200), C('burden', 360, 270), C('mitten', 360, 240), C('vulture', 360, 466), C('amber', 360, 389), P('coin', 320, 320), C('wedding', 360, 272)],
  },
  gravel: {
    back: [B('bg1', 640, 397), B('bg2', 640, 510), B('bg3', 640, 416)],
    papers: ['paper1', 'paper2'],
    more: [C('chocpot', 360, 409), C('chocjar', 360, 385), C('cacaoservice', 360, 270), C('teacups', 360, 237), C('pebble', 360, 367), P('pebble2', 320, 372), C('bottle', 360, 593), C('fossilpot', 360, 360), C('grinder', 360, 240), P('monuments', 320, 229)],
  },
};

/** The kitchen's road distance for a course (`producers.ts`). */
export function roadKm(id: CourseId): number {
  const p = PRODUCERS.find((x) => x.id === COURSE_FIELD[id].producer);
  return p ? p.km : 0;
}

/** Where a course's pictures are served from. */
export const pictureSrc = (id: CourseId, name: string, w: number, single?: boolean) => `/rebar-rutabaga/collage/course/${id}/${name}${single ? '' : `-${w}`}.webp`;

/**
 * The gravel's beans: cacao grows only within about 20 degrees of the equator, so from Göteborg's latitude the nearest
 * a bean can have started is this far south, measured along the meridian.
 */
export function kmToCacaoBelt(lat = HOUSE.lat, beltLat = 20): number {
  return Math.round((lat - beltLat) * KM_PER_DEGREE_LAT);
}
