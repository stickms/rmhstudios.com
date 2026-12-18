/* eslint-disable jsx-a11y/no-redundant-roles -- on a phone the schedule's table parts are display:block/grid, which drops the native table semantics in Safari; the explicit roles restore them */
/**
 * The rooms, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Rooms"): an atlas of
 * the sky and the earth. Sidney Hall's and Hevelius's constellation charts, Cellarius's Harmonia Macrocosmica, NASA's
 * nebulae, the Historic American Buildings Survey's drawings of a foundry and its pattern shop, Arduino's and Bromme's
 * geological sections, Olaus Magnus's sea chart, Dahlbergh's Göteborg and Sowerby's minerals collide on ultramarine,
 * safety orange, hot pink, lime and deep violet. Faces: Cinzel Decorative (titles), Syncopate (labels), Codystar (the
 * star ticker); reading text stays Alegreya.
 *
 * It keeps everything the plain page had: the 1:100 plan, the title block, the scale bar and the live coordinate
 * readout; choosing a room (the buttons on the room cards under the sheet) glides the view to it, dims the rest and
 * adds its dimension lines; the four rooms' words whether or not one is chosen; the materials schedule as a real
 * table. The plan is now redrawn in freehand ink (`lib/rebar-rutabaga/rooms-ink.ts`) around its true geometry. Added
 * for each room: its constellation and why, its acoustics, its seats (from dining.ts and plan.ts), the sun at seven in
 * the evening (computed, `lib/rebar-rutabaga/rooms-sky.ts`), its brightest star's highest climb over Göteborg and a
 * line of its history. Sources: `sources/rooms.md`.
 *
 * Motion. CSS at rest: pictures bob and sway, constellations drift across the plan and the sky, stars twinkle, the
 * ticker crawls, fields lean. CSS on scroll (scroll-driven, `@supports` so a browser without it keeps the finished
 * pose): the head's sky turns with the page, pictures ride four parallax depths, the sheet unfolds, the cards fly in
 * from alternating sides, the horizon slab sweeps, the schedule's rows slide in. JS, one `useLiveLoop` on the sheet:
 * the glide between rooms (every tier but Still), and on the full tier the plan's ink boils and the chosen room's
 * outline blooms. Still: nothing moves, nothing is hidden, the view snaps; server HTML is the still composition.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import {
  PASS,
  PLATFORM,
  ROOMS,
  ROOM_ORDER,
  SHEET,
  SHOP_TABLE,
  TABLES,
  bulbs,
  hallChairs,
  metresPerPx,
  shopChairs,
  viewFor,
} from '@/lib/rebar-rutabaga/plan';
import type { Rect, RoomId } from '@/lib/rebar-rutabaga/plan';
import { DINING, HALL_SEATS } from '@/lib/rebar-rutabaga/dining';
import {
  CONSTELLATIONS,
  ROOM_CONSTELLATION,
  chartPoints,
  highestAltitude,
  sevenPmAt,
  type Constellation,
  type SevenPm,
} from '@/lib/rebar-rutabaga/rooms-sky';
import {
  balloonCss,
  barb,
  groundPieces,
  inkLine,
  inkRect,
  lump,
  priceCss,
  splat,
  tagCss,
} from '@/lib/rebar-rutabaga/rooms-ink';
import {
  arrowPath,
  blobPath,
  boltPath,
  jitterPolygonCss,
  polygonCss,
  ribbonPath,
  rng,
  scribblePath,
  splatCss,
  starburstCss,
  tapeCss,
  wobbleLine,
} from '@/lib/rebar-rutabaga/organic';
import { materialText } from './copy';
import { lightName, roomNotes, roomsCaptions } from './rooms-copy';
import { RrLink } from './shared';
import { useLiveLoop } from './motion/useLiveLoop';

/** Every text pair the page sets, foreground on its flat field (checked at 4.5:1 in rooms.max.test.tsx). */
export const ROOMS_PAIRS: readonly (readonly [string, string])[] = [
  ['#14031f', '#c3ff2a'],
  ['#14031f', '#ff6a13'],
  ['#14031f', '#ff2e93'],
  ['#14031f', '#fff7ec'],
  ['#c3ff2a', '#24073f'],
  ['#fff7ec', '#24073f'],
  ['#fff7ec', '#1c2fe6'],
  ['#c3ff2a', '#1c2fe6'],
  ['#c3ff2a', '#14031f'],
  // the second pass's colours: ransom chips, tags, stamps and slips
  ['#14031f', '#ffe14d'],
  ['#14031f', '#2de2ff'],
  ['#14031f', '#6dffb3'],
  ['#14031f', '#c7a6ff'],
  ['#fff7ec', '#c8002e'],
  ['#fff7ec', '#006b5f'],
  ['#fff7ec', '#5a0f6e'],
  ['#7d0021', '#fff7ec'],
  ['#ffe14d', '#14031f'],
];

/**
 * The pairs set on a paper scan multiplied into the slip's colour. The scans' darkest pixel is 191 of 255, so each is
 * measured where the scan is darkest (rooms.max.test.tsx darkens the field by 191/255 per channel).
 */
export const ROOMS_PAPER_PAIRS: readonly (readonly [string, string])[] = [
  ['#14031f', '#c3ff2a'],
  ['#14031f', '#ffe14d'],
  ['#14031f', '#2de2ff'],
  ['#14031f', '#6dffb3'],
  ['#14031f', '#c7a6ff'],
  ['#14031f', '#fff7ec'],
  ['#7d0021', '#fff7ec'],
  ['#fff7ec', '#c8002e'],
  ['#fff7ec', '#006b5f'],
  ['#fff7ec', '#5a0f6e'],
  ['#fff7ec', '#1c2fe6'],
];
/** The darkest value in any of the page's paper scans (`p-*.webp`), 0 to 255. */
export const ROOMS_PAPER_MIN = 191;

/** The drawing references, in schedule order. The words are in `copy.ts`. */
const MATERIAL_REFS = ['M-01', 'M-02', 'M-03', 'M-04', 'M-05', 'M-06', 'M-07', 'M-08', 'M-09'] as const;

const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2);
const fmt = (n: number) => (Math.round(n * 10) / 10).toString();
const vb = (r: Rect) => `${r.x.toFixed(3)} ${r.y.toFixed(3)} ${r.w.toFixed(3)} ${r.h.toFixed(3)}`;

// ── pictures ──────────────────────────────────────────────────────────

const DIR = '/rebar-rutabaga/collage/rooms';

interface Pic {
  name: string;
  w: number;
  h: number;
  widths: readonly number[];
  /** Already cut out or printed as ink on alpha: no mask. */
  cut?: boolean;
}

const PICS = {
  ant: { name: 'ant', w: 620, h: 614, widths: [310, 620], cut: true },
  aquarius: { name: 'aquarius', w: 640, h: 796, widths: [320, 640] },
  arateum: { name: 'arateum', w: 560, h: 349, widths: [280, 560] },
  arduino: { name: 'arduino', w: 820, h: 219, widths: [410, 820], cut: true },
  coeli: { name: 'coeli', w: 680, h: 614, widths: [340, 680] },
  crane: { name: 'crane', w: 700, h: 746, widths: [350, 700], cut: true },
  erdrinde: { name: 'erdrinde', w: 960, h: 261, widths: [480, 960] },
  fornax: { name: 'fornax', w: 600, h: 224, widths: [300, 600] },
  foundry: { name: 'foundry', w: 900, h: 401, widths: [450, 900], cut: true },
  goteborg: { name: 'goteborg', w: 900, h: 202, widths: [450, 900] },
  hevelius: { name: 'hevelius', w: 720, h: 730, widths: [360, 720], cut: true },
  libra: { name: 'libra', w: 760, h: 558, widths: [380, 760] },
  needles: { name: 'needles', w: 420, h: 595, widths: [210, 420], cut: true },
  patternshop: { name: 'patternshop', w: 700, h: 483, widths: [350, 700], cut: true },
  quartz: { name: 'quartz', w: 460, h: 579, widths: [230, 460], cut: true },
  serpent: { name: 'serpent', w: 640, h: 420, widths: [320, 640] },
  trifid: { name: 'trifid', w: 520, h: 567, widths: [260, 520] },
  urania: { name: 'urania', w: 420, h: 753, widths: [210, 420] },
} as const satisfies Record<string, Pic>;

const srcOf = (p: Pic, w: number) => `${DIR}/${p.name}-${w}.webp`;

// ── the second pass: three layers of picture, paper behind text, many treatments of text ──────────────

/** Pictures added in the second pass (owner, 2026-12-17: "way more assets"). Sizes are the larger output. */
const MORE = {
  'g-sky': { name: 'g-sky', w: 1400, h: 405, widths: [700, 1400] },
  'g-slab': { name: 'g-slab', w: 1400, h: 982, widths: [700, 1400] },
  'g-wave': { name: 'g-wave', w: 1400, h: 864, widths: [700, 1400] },
  'g-italy': { name: 'g-italy', w: 1400, h: 922, widths: [700, 1400] },
  'g-sunset': { name: 'g-sunset', w: 1400, h: 902, widths: [700, 1400] },
  'g-news': { name: 'g-news', w: 1400, h: 1067, widths: [700, 1400] },
  'g-map': { name: 'g-map', w: 1400, h: 1246, widths: [700, 1400] },
  'g-aurora': { name: 'g-aurora', w: 1400, h: 467, widths: [700, 1400] },
  maffet: { name: 'maffet', w: 300, h: 645, widths: [150, 300] },
  nocturne: { name: 'nocturne', w: 600, h: 459, widths: [300, 600] },
  vespucci: { name: 'vespucci', w: 560, h: 390, widths: [280, 560] },
  armillary: { name: 'armillary', w: 480, h: 452, widths: [240, 480] },
  surveyor: { name: 'surveyor', w: 420, h: 760, widths: [210, 420] },
  furnace: { name: 'furnace', w: 620, h: 529, widths: [310, 620] },
  mishima: { name: 'mishima', w: 560, h: 351, widths: [280, 560] },
  maisaka: { name: 'maisaka', w: 560, h: 375, widths: [280, 560] },
  sumida: { name: 'sumida', w: 560, h: 811, widths: [280, 560] },
  foundryman: { name: 'foundryman', w: 440, h: 534, widths: [220, 440] },
  greyiron: { name: 'greyiron', w: 560, h: 454, widths: [280, 560] },
  haystacks: { name: 'haystacks', w: 560, h: 326, widths: [280, 560] },
  moonrise: { name: 'moonrise', w: 560, h: 363, widths: [280, 560] },
  gardini: { name: 'gardini', w: 460, h: 537, widths: [230, 460] },
  meschianza: { name: 'meschianza', w: 440, h: 596, widths: [220, 440] },
  typesfire: { name: 'typesfire', w: 520, h: 328, widths: [260, 520] },
  qita: { name: 'qita', w: 420, h: 702, widths: [210, 420] },
  specimen: { name: 'specimen', w: 560, h: 338, widths: [280, 560] },
  textile: { name: 'textile', w: 560, h: 456, widths: [280, 560] },
  milky: { name: 'milky', w: 600, h: 544, widths: [300, 600] },
  moon: { name: 'moon', w: 420, h: 470, widths: [210, 420] },
  mapsampler: { name: 'mapsampler', w: 520, h: 552, widths: [260, 520] },
  kasuga: { name: 'kasuga', w: 380, h: 360, widths: [190, 380] },
  architect: { name: 'architect', w: 460, h: 689, widths: [230, 460] },
  sundial: { name: 'sundial', w: 460, h: 457, widths: [230, 460] },
  plants: { name: 'plants', w: 460, h: 586, widths: [230, 460] },
  bridgedeck: { name: 'bridgedeck', w: 440, h: 650, widths: [220, 440] },
  wave: { name: 'wave', w: 560, h: 532, widths: [280, 560] },
  astrolabe: { name: 'astrolabe', w: 360, h: 548, widths: [180, 360], cut: true },
  balance: { name: 'balance', w: 360, h: 370, widths: [180, 360], cut: true },
  scalebox: { name: 'scalebox', w: 360, h: 259, widths: [180, 360], cut: true },
  steelyard: { name: 'steelyard', w: 360, h: 286, widths: [180, 360], cut: true },
  candle: { name: 'candle', w: 300, h: 514, widths: [150, 300], cut: true },
  shamdan: { name: 'shamdan', w: 320, h: 368, widths: [160, 320], cut: true },
  lantern: { name: 'lantern', w: 320, h: 397, widths: [160, 320], cut: true },
  mamluk: { name: 'mamluk', w: 320, h: 462, widths: [160, 320], cut: true },
  dragonfly: { name: 'dragonfly', w: 340, h: 457, widths: [170, 340], cut: true },
  clogs: { name: 'clogs', w: 360, h: 221, widths: [180, 360], cut: true },
  mirror: { name: 'mirror', w: 360, h: 352, widths: [180, 360], cut: true },
} as const satisfies Record<string, Pic>;

/** Light paper, newsprint, cloth and ledger scans, multiplied into a slip's colour so its text sits on a surface. */
const PAPERS = {
  ledger: 'p-ledger',
  cloth: 'p-cloth',
  weave: 'p-weave',
  lattice: 'p-lattice',
  smudge: 'p-smudge',
} as const;
type Paper = keyof typeof PAPERS;
const paperBg = (p: Paper): CSSProperties => ({ backgroundImage: `url(${DIR}/${PAPERS[p]}-640.webp)` });

type Tone =
  | 'lime'
  | 'orange'
  | 'pink'
  | 'ultra'
  | 'violet'
  | 'paper'
  | 'yellow'
  | 'cyan'
  | 'mint'
  | 'lavender'
  | 'crimson'
  | 'teal'
  | 'plum';

/** A picture element: two widths, its true size, decorative, lazy unless it opens the page. */
function Img({
  pic,
  sizes,
  eager,
  style,
  className,
}: {
  pic: Pic;
  sizes: string;
  eager?: boolean;
  style?: CSSProperties;
  className?: string;
}) {
  return (
    <img
      className={className}
      src={srcOf(pic, pic.widths[0]!)}
      srcSet={pic.widths.map((w) => `${srcOf(pic, w)} ${w}w`).join(', ')}
      sizes={sizes}
      width={pic.w}
      height={pic.h}
      alt=""
      loading={eager ? 'eager' : 'lazy'}
      decoding="async"
      style={style}
      suppressHydrationWarning
    />
  );
}

type Mask = 'blob' | 'burst' | 'splat' | 'torn';
const maskCss = (mask: Mask, seed: number, rough = 0.16) =>
  mask === 'burst'
    ? starburstCss({ seed, rays: 22, inner: 0.82, jitter: 0.16 })
    : mask === 'splat'
      ? splatCss({ seed, fingers: 9 })
      : mask === 'torn'
        ? jitterPolygonCss({ seed, tear: 3.4, perSide: 22 })
        : polygonCss({ seed, roughness: rough, spikes: 0.04 });

/** A ground: a large toned picture under a section's fields and slips, never tiled, still below the full tier. */
function Ground({ pic, className, eager, clip }: { pic: Pic; className: string; eager?: boolean; clip?: string }) {
  return (
    <span className={`ro-ground ${className}`} aria-hidden="true" style={clip ? ({ '--clip': clip } as CSSProperties) : undefined}>
      <Img pic={pic} sizes="100vw" eager={eager} />
    </span>
  );
}

/**
 * A section's ground as three overlapping torn pieces of different sizes, offsets and tilts (`groundPieces`), so the
 * background reads as a collage and never as a column of equal strips. Still below the full tier like every ground.
 */
function Pieces({ pics, seed, className, flip }: { pics: readonly [Pic, Pic, Pic]; seed: number; className: string; flip?: boolean }) {
  const wide = groundPieces(seed, { flip });
  const phone = groundPieces(seed + 1, { phone: true });
  return (
    <>
      {pics.map((pic, i) => {
        const d = wide[i]!;
        const m = phone[i]!;
        const style = {
          '--x': `${d.x}%`,
          '--y': `${d.y}%`,
          '--w': `${d.w}%`,
          '--h': `${d.h}%`,
          '--r': `${d.r}deg`,
          '--xm': `${m.x}%`,
          '--ym': `${m.y}%`,
          '--wm': `${m.w}%`,
          '--hm': `${m.h}%`,
          '--rm': `${m.r}deg`,
          clipPath: jitterPolygonCss({ seed: seed + 7 * i, tear: 2.6 + i * 0.5, perSide: 20 + i * 3 }),
        } as CSSProperties;
        return (
          <span key={i} className={`ro-ground ro-piece ${className}`} style={style} aria-hidden="true">
            <Img pic={pic} sizes={`(max-width: 640px) 130vw, ${Math.round(d.w)}vw`} />
          </span>
        );
      })}
    </>
  );
}

/** The schedule's grounds' torn outlines, used on phones only (a wide screen shows the first alone, full bleed). */
const SCHED_CLIP = [
  jitterPolygonCss({ seed: 2061, tear: 1.4, perSide: 22 }),
  jitterPolygonCss({ seed: 2062, tear: 3.2, perSide: 18 }),
  jitterPolygonCss({ seed: 2063, tear: 2.8, perSide: 26 }),
] as const;

/** A middle picture in the flow beside the text, masked by a wobbling outline (cut-outs float on their own alpha). */
function Mid({
  pic,
  className,
  seed,
  mask = 'blob',
  sizes = '(max-width: 640px) 46vw, 300px',
}: {
  pic: Pic;
  className: string;
  seed: number;
  mask?: Mask;
  sizes?: string;
}) {
  return (
    <span className={`ro-mid ${className}`} aria-hidden="true">
      <span className="ro-bob">
        <Img pic={pic} sizes={sizes} style={pic.cut ? undefined : { clipPath: maskCss(mask, seed) }} />
      </span>
    </span>
  );
}

/** A decorative shape cut from paper: a starburst, a splat, a strip of tape or a torn scrap, in a clashing colour. */
function Shape({
  kind,
  seed,
  tone,
  className,
  paper,
}: {
  kind: 'burst' | 'splat' | 'tape' | 'torn';
  seed: number;
  tone: Tone;
  className: string;
  paper?: Paper;
}) {
  const clipPath =
    kind === 'burst'
      ? starburstCss({ seed, rays: 15, inner: 0.5, jitter: 0.3 })
      : kind === 'splat'
        ? splatCss({ seed, fingers: 8 })
        : kind === 'tape'
          ? tapeCss({ seed })
          : jitterPolygonCss({ seed, tear: 6, perSide: 14 });
  return (
    <span
      className={`ro-shape ro-t-${tone} ${className}`}
      aria-hidden="true"
      style={{ clipPath, ...(paper ? paperBg(paper) : {}) }}
    />
  );
}

/** A drawn line art shape: a zigzag bolt, a ribbon, a scribble or a wobbly arrow (aria-hidden SVG, straight steps). */
function Ink({
  kind,
  seed,
  className,
}: {
  kind: 'bolt' | 'ribbon' | 'scribble' | 'arrow';
  seed: number;
  className: string;
}) {
  const d =
    kind === 'bolt'
      ? boltPath({ seed, x1: 8, y1: 4, x2: 92, y2: 96, w: 18, teeth: 5 })
      : kind === 'ribbon'
        ? ribbonPath({ seed, x1: 2, y1: 50, x2: 98, y2: 50, w: 9, amp: 10 })
        : kind === 'scribble'
          ? scribblePath({ seed, x: 4, y: 10, w: 92, h: 80, loops: 8 })
          : arrowPath({ seed, x1: 6, y1: 20, x2: 90, y2: 80, w: 3.4, head: 3 });
  return (
    <svg
      className={`ro-ink ro-ink-${kind} ${className}`}
      viewBox="0 0 100 100"
      preserveAspectRatio="none"
      aria-hidden="true"
      focusable="false"
    >
      <path d={d} />
    </svg>
  );
}

/** A ransom note: each word of a line in its own face and colour. The words stay one string for a reader. */
function Ransom({ text, className = '' }: { text: string; className?: string }) {
  const words = text.split(' ');
  return (
    <span className={`ro-ransom ${className}`} dir="auto">
      {words.map((w, i) => (
        <span key={`${i}-${w}`} className={`ro-rw ro-rw-${i % 6}`}>
          {w}
          {i < words.length - 1 ? ' ' : ''}
        </span>
      ))}
    </span>
  );
}

/** Words set along a wobbling path (SVG textPath). The text is real, selectable and in reading order. */
function Curve({
  id,
  text,
  seed,
  className,
  lift = 14,
}: {
  id: string;
  text: string;
  seed: number;
  className: string;
  lift?: number;
}) {
  return (
    <svg className={`ro-curve ${className}`} viewBox="0 0 420 70" focusable="false">
      <path
        id={id}
        className="ro-curve-path"
        d={wobbleLine({ seed, x1: 6, y1: 58, x2: 414, y2: 58 - lift, amp: 7, step: 26 })}
      />
      <text className="ro-curve-text">
        <textPath href={`#${id}`}>{text}</textPath>
      </text>
    </svg>
  );
}

/** A decorative picture: a parallax layer, a bob inside it, the picture masked by a wobbling outline unless it floats on alpha. */
function Cut({
  pic,
  className,
  seed,
  depth = 2,
  sizes,
  eager,
  rough = 0.16,
  mask = 'blob',
}: {
  pic: Pic;
  className: string;
  seed: number;
  depth?: 1 | 2 | 3 | 4;
  sizes: string;
  eager?: boolean;
  rough?: number;
  mask?: Mask;
}) {
  const style: CSSProperties | undefined = pic.cut ? undefined : { clipPath: maskCss(mask, seed, rough) };
  return (
    <span className={`ro-cut ro-d${depth} ${className}`} aria-hidden="true">
      <span className="ro-bob">
        <Img pic={pic} sizes={sizes} eager={eager} style={style} />
      </span>
    </span>
  );
}

/** A flat colour field with a torn outline for text to sit on. The clip is on a decorative child, never on a control. */
function Field({
  seed,
  tone,
  className = '',
  children,
  as: As = 'div',
  id,
  labelledBy,
  tear = 2.2,
  paper,
}: {
  seed: number;
  tone: Tone;
  className?: string;
  children: ReactNode;
  as?: 'div' | 'section' | 'header' | 'li' | 'footer' | 'figure';
  id?: string;
  labelledBy?: string;
  tear?: number;
  paper?: Paper;
}) {
  return (
    <As
      className={`ro-field ro-t-${tone}${paper ? ' ro-papered' : ''} ${className}`}
      id={id}
      aria-labelledby={labelledBy}
    >
      <span
        className="ro-field-bg"
        aria-hidden="true"
        style={{ clipPath: jitterPolygonCss({ seed, tear, perSide: 22 }), ...(paper ? paperBg(paper) : {}) }}
      />
      {children}
    </As>
  );
}

// ── constellations ────────────────────────────────────────────────────

/** A constellation as freehand lines between spiky star splats, in a w × h box at (x, y). */
function Figure({
  c,
  x,
  y,
  w,
  h,
  seed,
  amp = 1.2,
  starScale = 1,
  className,
}: {
  c: Constellation;
  x: number;
  y: number;
  w: number;
  h: number;
  seed: number;
  amp?: number;
  starScale?: number;
  className?: string;
}) {
  const pts = chartPoints(c, w, h, Math.min(w, h) * 0.12);
  // The place is the outer group's attribute and any CSS loop runs on the inner group. On one group the loop's
  // transform replaced the attribute (the figures piled up at the sheet's corner) and Chrome could not run the loop
  // off the main thread.
  return (
    <g transform={`translate(${x} ${y})`}>
      <g className={className}>
        {c.lines.map(([a, b], i) => (
          <path
            key={`l${i}`}
            className="ro-fig-line"
            d={wobbleLine({
              seed: seed + i * 5,
              x1: pts[a]!.x,
              y1: pts[a]!.y,
              x2: pts[b]!.x,
              y2: pts[b]!.y,
              amp,
              step: Math.max(2, w / 40),
            })}
          />
        ))}
        {pts.map((p, i) => (
          <path
            key={`s${i}`}
            className="ro-star"
            style={{ '--tw': `${2.2 + ((i * 7 + seed) % 9) * 0.37}s` } as CSSProperties}
            d={splat(p.x, p.y, (1.6 + (5 - p.mag) * 1.5) * starScale, seed + i * 11, 5 + (i % 3))}
          />
        ))}
      </g>
    </g>
  );
}

// ── the sheet ─────────────────────────────────────────────────────────

interface Ink {
  el: SVGPathElement;
  r: Rect;
  seed: number;
  amp: number;
  room: RoomId;
}
type Reg = (key: string, r: Rect, seed: number, amp: number, room: RoomId) => (el: SVGPathElement | null) => void;

function InkRect({
  k,
  r,
  seed,
  amp = 0.09,
  room,
  reg,
  className,
}: {
  k: string;
  r: Rect;
  seed: number;
  amp?: number;
  room: RoomId;
  reg: Reg;
  className: string;
}) {
  return <path ref={reg(k, r, seed, amp, room)} className={className} d={inkRect(r, seed, { amp })} />;
}

function Dim({
  x1,
  y1,
  x2,
  y2,
  label,
  side,
  seed,
}: {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  label: string;
  side: 'h' | 'v';
  seed: number;
}) {
  const mx = (x1 + x2) / 2;
  const my = (y1 + y2) / 2;
  const ang = Math.atan2(y2 - y1, x2 - x1);
  return (
    <g className="ro-dim">
      <path d={inkLine(x1, y1, x2, y2, seed, { amp: 0.12 })} />
      {side === 'h' ? (
        <>
          <path d={inkLine(x1, y1 - 0.6, x1 + 0.05, y1 + 0.6, seed + 1, { amp: 0.04, step: 0.12 })} />
          <path d={inkLine(x2, y2 - 0.6, x2 - 0.05, y2 + 0.6, seed + 2, { amp: 0.04, step: 0.12 })} />
        </>
      ) : (
        <>
          <path d={inkLine(x1 - 0.6, y1, x1 + 0.6, y1 + 0.05, seed + 1, { amp: 0.04, step: 0.12 })} />
          <path d={inkLine(x2 - 0.6, y2, x2 + 0.6, y2 - 0.05, seed + 2, { amp: 0.04, step: 0.12 })} />
        </>
      )}
      <path className="ro-dim-head" d={barb(x2, y2, ang, 0.75, seed + 3)} />
      <path className="ro-dim-head" d={barb(x1, y1, ang + Math.PI, 0.75, seed + 4)} />
      {side === 'h' ? (
        <text x={mx} y={y1 - 0.5} textAnchor="middle">
          {label}
        </text>
      ) : (
        <text x={x1 - 0.7} y={my} textAnchor="end" dominantBaseline="middle">
          {label}
        </text>
      )}
    </g>
  );
}

function Sheet({
  sel,
  view,
  svgRef,
  reg,
  t,
}: {
  sel: RoomId | null;
  view: Rect;
  svgRef: React.RefObject<SVGSVGElement | null>;
  reg: Reg;
  t: TFunction;
}) {
  const chairs = useMemo(() => hallChairs(), []);
  const shop = useMemo(() => shopChairs(), []);
  const lamps = useMemo(() => bulbs(), []);
  const grid = useMemo(() => {
    const out: string[] = [];
    for (let x = Math.ceil(SHEET.x / 5) * 5; x <= SHEET.x + SHEET.w; x += 5)
      out.push(inkLine(x, SHEET.y + 0.2, x, SHEET.y + SHEET.h - 0.2, 400 + x, { amp: 0.1, step: 0.8 }));
    for (let y = Math.ceil(SHEET.y / 5) * 5; y <= SHEET.y + SHEET.h; y += 5)
      out.push(inkLine(SHEET.x + 0.2, y, SHEET.x + SHEET.w - 0.2, y, 600 + y, { amp: 0.1, step: 0.8 }));
    return out;
  }, []);
  const on = (id: RoomId) => (sel === id ? 'true' : 'false');
  const hall = ROOMS.hall;
  const sw = ROOMS.weighbridge;
  const sp = ROOMS.patterns;
  const bath = ROOMS.bath;
  const shopTable = { ...SHOP_TABLE, x: SHOP_TABLE.x + 0.5 };
  const bloomR = sel ? ROOMS[sel] : null;
  return (
    <svg
      ref={svgRef}
      className="ro-plan"
      data-sel={sel ?? ''}
      viewBox={vb(view)}
      style={{ '--k': 0.044 } as CSSProperties}
      role="img"
      aria-label={t('rooms.sheetLabel', { ns: 'c-rebar-rutabaga',
        defaultValue:
          'Plan of the building at 1:100: the weighbridge lobby on the left, the foundry hall 31 by 14 metres with six tables and twenty-two chairs, the bath along its north wall, and the pattern shop on the right with one table for ten.',
      })}
    >
      <g className="ro-grid" aria-hidden="true">
        {grid.map((d, i) => (
          <path key={i} d={d} />
        ))}
      </g>

      {/* the chosen room blooms: a second, looser outline that swells and fades (finished pose under Still) */}
      {bloomR ? (
        <path
          key={sel}
          className="ro-bloom"
          d={inkRect(
            { x: bloomR.x - 0.35, y: bloomR.y - 0.35, w: bloomR.w + 0.7, h: bloomR.h + 0.7 },
            900 + ROOM_ORDER.indexOf(sel!),
            { amp: 0.22, over: 0.5 },
          )}
        />
      ) : null}

      {/* the weighbridge lobby */}
      <g className="ro-room-g" data-on={on('weighbridge')}>
        <InkRect k="sw" r={sw} seed={11} room="weighbridge" reg={reg} className="ro-wall" />
        <InkRect k="platform" r={PLATFORM} seed={21} amp={0.06} room="weighbridge" reg={reg} className="ro-furn" />
        <path
          className="ro-hair"
          d={
            inkLine(PLATFORM.x, PLATFORM.y, PLATFORM.x + PLATFORM.w, PLATFORM.y + PLATFORM.h, 31) +
            inkLine(PLATFORM.x + PLATFORM.w, PLATFORM.y, PLATFORM.x, PLATFORM.y + PLATFORM.h, 32)
          }
        />
        <text className="ro-label" x={sw.x} y={sw.y + sw.h + 0.9}>
          {t('rooms.bridgeTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'The weighbridge' })}
        </text>
        <text className="ro-note" x={sw.x + 0.5} y={sw.y + 1}>
          {t('rooms.sheetPlatform', { ns: 'c-rebar-rutabaga', defaultValue: 'Platform scale, 20 t' })}
        </text>
      </g>

      {/* the foundry hall */}
      <g className="ro-room-g" data-on={on('hall')}>
        <InkRect k="hall" r={hall} seed={41} amp={0.12} room="hall" reg={reg} className="ro-wall" />
        <path
          className="ro-door"
          d={
            inkLine(hall.x, 6, hall.x, 8, 43, { amp: 0.05, step: 0.2 }) +
            inkLine(hall.x + hall.w, 6, hall.x + hall.w, 8, 44, { amp: 0.05, step: 0.2 })
          }
        />
        <g className="ro-crane" aria-hidden="true">
          <path d={inkLine(0.4, 3.4, hall.w - 0.4, 3.4, 45, { amp: 0.08, step: 0.5 })} />
          <path d={inkLine(0.4, 10.6, hall.w - 0.4, 10.6, 46, { amp: 0.08, step: 0.5 })} />
        </g>
        {TABLES.map((tb, i) => (
          <g key={i}>
            <InkRect k={`table${i}`} r={tb} seed={50 + i * 7} amp={0.05} room="hall" reg={reg} className="ro-furn" />
            <path className="ro-flame" d={splat(tb.x + tb.w / 2, tb.y + tb.h / 2, 0.32, 70 + i)} />
          </g>
        ))}
        {chairs.map((c, i) => (
          <path key={i} className="ro-chair" d={lump(c.x, c.y, 0.27, 100 + i)} />
        ))}
        <g className="ro-lamps" aria-hidden="true">
          {lamps.map((l, i) => (
            <path key={i} d={splat(l.x, l.y, 0.3, 140 + i, 4 + (i % 3))} />
          ))}
        </g>
        <text className="ro-label" x={hall.x + 0.6} y={hall.y + hall.h - 0.5}>
          {t('rooms.hallTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'The foundry hall' })}
        </text>
      </g>

      {/* the bath and the pass, along the north wall */}
      <g className="ro-room-g" data-on={sel === 'bath' || sel === 'hall' ? 'true' : 'false'}>
        <InkRect k="bath" r={bath} seed={171} amp={0.07} room="bath" reg={reg} className="ro-bathbox" />
        <path
          className="ro-hair ro-water"
          d={inkLine(bath.x + 0.3, bath.y + 0.9, bath.x + bath.w - 0.3, bath.y + 0.9, 173, { amp: 0.16, step: 0.2 })}
        />
        <InkRect k="pass" r={PASS} seed={181} amp={0.05} room="bath" reg={reg} className="ro-furn" />
        <text className="ro-note" x={bath.x} y={bath.y - 0.5}>
          {t('rooms.sheetBath', { ns: 'c-rebar-rutabaga', defaultValue: 'Calcium bath, 4 °C, behind glass' })}
        </text>
        <text className="ro-note" x={PASS.x} y={PASS.y + PASS.h + 0.7}>
          {t('rooms.sheetPass', { ns: 'c-rebar-rutabaga', defaultValue: 'Pass, 4.8 m' })}
        </text>
      </g>

      {/* the pattern shop */}
      <g className="ro-room-g" data-on={on('patterns')}>
        <InkRect k="sp" r={sp} seed={201} room="patterns" reg={reg} className="ro-wall" />
        <path
          className="ro-templates"
          aria-hidden="true"
          d={inkRect({ x: sp.x + 0.35, y: sp.y + 0.35, w: sp.w - 0.7, h: sp.h - 0.7 }, 205, { amp: 0.06, over: 0 })}
        />
        <InkRect k="shoptable" r={shopTable} seed={211} amp={0.05} room="patterns" reg={reg} className="ro-furn" />
        {shop.map((c, i) => (
          <path key={i} className="ro-chair" d={lump(c.x + 0.5, c.y, 0.27, 220 + i)} />
        ))}
        {[0, 1, 2].map((i) => (
          <path
            key={i}
            className="ro-flame"
            d={splat(SHOP_TABLE.x + 0.5 + 0.9 + i * 1.8, SHOP_TABLE.y + 0.5, 0.32, 240 + i)}
          />
        ))}
        <text className="ro-label" x={sp.x + 0.6} y={sp.y + sp.h + 0.9}>
          {t('rooms.patternsTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'The pattern shop' })}
        </text>
        <text className="ro-note" x={sp.x + 0.4} y={sp.y - 0.6}>
          {t('rooms.sheetTemplates', { ns: 'c-rebar-rutabaga', defaultValue: '212 templates on the walls' })}
        </text>
      </g>

      {/* dimension lines for the chosen room */}
      {sel ? (
        <g aria-hidden="true">
          <Dim
            seed={300}
            x1={ROOMS[sel].x}
            y1={ROOMS[sel].y + ROOMS[sel].h + (sel === 'bath' ? 2.6 : 2.4)}
            x2={ROOMS[sel].x + ROOMS[sel].w}
            y2={ROOMS[sel].y + ROOMS[sel].h + (sel === 'bath' ? 2.6 : 2.4)}
            label={`${fmt(ROOMS[sel].w)} m`}
            side="h"
          />
          <Dim
            seed={310}
            x1={ROOMS[sel].x - 1.4}
            y1={ROOMS[sel].y}
            x2={ROOMS[sel].x - 1.4}
            y2={ROOMS[sel].y + ROOMS[sel].h}
            label={`${fmt(ROOMS[sel].h)} m`}
            side="v"
          />
        </g>
      ) : null}
    </svg>
  );
}

/**
 * Writes `--u`, the svg's pixels per viewBox unit, so its drifting figures can draw strokes of a fixed screen width
 * without `vector-effect: non-scaling-stroke`: with that on the lines, Chrome could not run the drift on the
 * compositor and ticked the main thread every frame (measured: 60 main frames a second per figure). A callback ref.
 */
function strokeUnit(svg: SVGSVGElement | null) {
  if (!svg || typeof ResizeObserver === 'undefined') return;
  const set = () => {
    const vb = svg.viewBox.baseVal;
    if (vb && vb.width > 0 && svg.clientWidth > 0) svg.style.setProperty('--u', (svg.clientWidth / vb.width).toFixed(4));
  };
  set();
  const ro = new ResizeObserver(set);
  ro.observe(svg);
  return () => ro.disconnect();
}

/** The constellations that drift over the plan, under its ink (each over its own room). */
function PlanSky() {
  const w = SHEET.w * 10;
  const h = SHEET.h * 10;
  const at = (id: RoomId) => ROOMS[id];
  const box = (id: RoomId, pw: number, ph: number) => ({
    x: (at(id).x + at(id).w / 2 - SHEET.x) * 10 - pw / 2,
    y: (at(id).y + at(id).h / 2 - SHEET.y) * 10 - ph / 2,
  });
  return (
    <svg
      ref={strokeUnit}
      className="ro-plansky"
      viewBox={`0 0 ${w} ${h}`}
      preserveAspectRatio="none"
      aria-hidden="true"
      focusable="false"
    >
      {ROOM_ORDER.map((id, i) => {
        const pw = id === 'hall' ? 190 : id === 'bath' ? 150 : 110;
        const ph = id === 'hall' ? 120 : id === 'bath' ? 80 : 110;
        const p = box(id, pw, ph);
        return (
          <Figure
            key={id}
            c={CONSTELLATIONS[ROOM_CONSTELLATION[id]]}
            x={p.x}
            y={p.y + (id === 'bath' ? -40 : 0)}
            w={pw}
            h={ph}
            seed={700 + i * 40}
            amp={1.6}
            starScale={1.4}
            className={`ro-drift ro-drift-${i + 1}`}
          />
        );
      })}
    </svg>
  );
}

// ── the sun at seven ──────────────────────────────────────────────────

function useSevenPm(): SevenPm {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    setNow(new Date());
    const id = window.setInterval(() => setNow(new Date()), 10 * 60_000);
    return () => window.clearInterval(id);
  }, []);
  return useMemo(() => sevenPmAt(now), [now]);
}

/** The horizon at seven: the twilight bands as freehand strokes, today's sun, and the two solstices. */
// The night the chart stands in: small spiky stars scattered over the sky above the horizon, one path.
const SUN_STARS = (() => {
  const r = rng(851);
  const out: string[] = [];
  for (let i = 0; i < 34; i++)
    out.push(splat(40 + r() * 520, -38 + r() * 120, 1.6 + r() * 3.4, 860 + i, 4 + Math.floor(r() * 3)));
  return out.join(' ');
})();

function SunChart({ sky, deg, t }: { sky: SevenPm; deg: (n: number) => string; t: TFunction }) {
  const W = 600;
  const yOf = (alt: number) => 96 - alt * 2.7;
  const bands: [number, string][] = [
    [0, t('rooms.max.chartHorizon', { ns: 'c-rebar-rutabaga', defaultValue: 'Horizon' })],
    [-6, '−6°'],
    [-12, '−12°'],
    [-18, '−18°'],
  ];
  return (
    <svg
      className="ro-sun"
      viewBox={`0 0 ${W} 190`}
      role="img"
      aria-label={t('rooms.max.chartLabel', { ns: 'c-rebar-rutabaga',
        defaultValue:
          'The sun’s height at 19:00 over Göteborg: today {{today}} degrees, on 21 June {{june}}, on 21 December {{dec}}.',
        today: deg(sky.alt),
        june: deg(sky.june),
        dec: deg(sky.december),
      })}
    >
      <path
        className="ro-sun-sky"
        d={blobPath({ seed: 811, cx: W / 2, cy: 40, r: 120, aspect: 2.6, roughness: 0.2 })}
      />
      <path className="ro-sun-stars" d={SUN_STARS} />
      {bands.map(([a, label], i) => (
        <g key={a}>
          <path
            className={i === 0 ? 'ro-sun-horizon' : 'ro-sun-band'}
            d={wobbleLine({ seed: 820 + i, x1: 16, y1: yOf(a), x2: W - 16, y2: yOf(a), amp: i === 0 ? 3 : 2, step: 8 })}
          />
          <text className="ro-sun-label" x={W - 20} y={yOf(a) - 4} textAnchor="end">
            {label}
          </text>
        </g>
      ))}
      <path className="ro-sun-mark" d={splat(110, yOf(sky.june), 9, 841, 7)} />
      <text className="ro-sun-label" x={128} y={yOf(sky.june) + 4}>
        {t('rooms.max.chartJune', { ns: 'c-rebar-rutabaga', defaultValue: '21 June' })}
      </text>
      <path className="ro-sun-mark" d={splat(470, yOf(sky.december), 9, 842, 7)} />
      <text className="ro-sun-label" x={452} y={yOf(sky.december) + 4} textAnchor="end">
        {t('rooms.max.chartDecember', { ns: 'c-rebar-rutabaga', defaultValue: '21 December' })}
      </text>
      <g className="ro-sun-today">
        <path className="ro-sun-now" d={splat(300, yOf(sky.alt), 17, 843, 9)} />
        <text
          className="ro-sun-label ro-sun-label-now"
          x={300}
          y={yOf(sky.alt) + (sky.alt > -20 ? 34 : -24)}
          textAnchor="middle"
        >
          {t('rooms.max.chartToday', { ns: 'c-rebar-rutabaga', defaultValue: 'Today, {{deg}}°', deg: deg(sky.alt) })}
        </text>
      </g>
    </svg>
  );
}

// ── the page ──────────────────────────────────────────────────────────

/** Each room's card: its ground, the picture the opening words flow round, the pictures between its slips, the
 * cut-outs over its seams, and the colours of its slips (no two neighbours alike). */
const CARD_SET: Record<
  RoomId,
  {
    grounds: readonly [Pic, Pic, Pic];
    float: Pic;
    mid: Pic;
    row: readonly [Pic, Pic];
    row2: readonly [Pic, Pic];
    fg: readonly [Pic, Pic];
    a: Tone;
    b: Tone;
    c: Tone;
    d: Tone;
    paper: readonly [Paper, Paper, Paper];
  }
> = {
  weighbridge: {
    grounds: [MORE['g-aurora'], MORE['g-map'], MORE['g-italy']],
    float: MORE.steelyard,
    mid: MORE.vespucci,
    row: [MORE.surveyor, MORE.maffet],
    row2: [MORE.specimen, MORE.foundryman],
    fg: [MORE.balance, MORE.scalebox],
    a: 'lime',
    b: 'crimson',
    c: 'cyan',
    d: 'yellow',
    paper: ['ledger', 'weave', 'lattice'],
  },
  hall: {
    grounds: [MORE['g-italy'], MORE['g-wave'], MORE['g-aurora']],
    float: MORE.candle,
    mid: MORE.furnace,
    row: [MORE.greyiron, MORE.haystacks],
    row2: [MORE.textile, MORE.architect],
    fg: [MORE.lantern, MORE.shamdan],
    a: 'yellow',
    b: 'teal',
    c: 'lavender',
    d: 'mint',
    paper: ['cloth', 'smudge', 'ledger'],
  },
  bath: {
    grounds: [MORE['g-wave'], MORE['g-slab'], MORE['g-italy']],
    float: MORE.clogs,
    mid: MORE.wave,
    row: [MORE.mishima, MORE.maisaka],
    row2: [MORE.sumida, MORE.plants],
    fg: [MORE.mamluk, MORE.dragonfly],
    a: 'cyan',
    b: 'plum',
    c: 'yellow',
    d: 'lime',
    paper: ['lattice', 'cloth', 'weave'],
  },
  patterns: {
    grounds: [MORE['g-map'], MORE['g-wave'], MORE['g-aurora']],
    float: MORE.astrolabe,
    mid: MORE.mapsampler,
    row: [MORE.armillary, MORE.gardini],
    row2: [MORE.meschianza, MORE.typesfire],
    fg: [MORE.mirror, MORE.sundial],
    a: 'mint',
    b: 'ultra',
    c: 'paper',
    d: 'lavender',
    paper: ['smudge', 'ledger', 'cloth'],
  },
};

/** The outline the opening words of each card flow round (the same lumpy outline that clips the picture). */
const FLOAT_SHAPE = polygonCss({ seed: 1777, roughness: 0.18, spikes: 0.05 });
/** The schedule's rows each carry a small cut-out in the gap below them (a CSS background, so the table stays a table). */
const ROW_PICS: readonly Pic[] = [
  MORE.candle,
  MORE.balance,
  MORE.lantern,
  MORE.scalebox,
  MORE.shamdan,
  MORE.steelyard,
  MORE.mamluk,
  MORE.clogs,
  MORE.dragonfly,
];
const CARD_CAP = {
  weighbridge: 'libra',
  hall: 'fornax',
  bath: 'aquarius',
  patterns: 'patternshop',
} as const satisfies Record<RoomId, string>;
const CARD_PIC: Record<RoomId, Pic> = {
  weighbridge: PICS.libra,
  hall: PICS.fornax,
  bath: PICS.aquarius,
  patterns: PICS.patternshop,
};

export function RoomsPage() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const lang = i18n.language || 'en';
  const [sel, setSel] = useState<RoomId | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const drawRef = useRef<HTMLDivElement>(null);
  const readout = useRef<HTMLSpanElement>(null);
  const scaleBar = useRef<HTMLSpanElement>(null);
  const cur = useRef<Rect>(viewFor(null));
  const pan = useRef<HTMLDivElement>(null);
  const sky = useSevenPm();
  const deg = useCallback(
    (n: number) =>
      new Intl.NumberFormat(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(Math.abs(n)),
    [lang],
  );
  const signed = useCallback((n: number) => (n < 0 ? '−' : '+') + deg(n), [deg]);

  // On a phone the sheet is not zoomed to a room: it keeps one legible scale inside a region you pan, and choosing a
  // room slides the region to it. (Zooming to fit the whole sheet in 390 px left every label on top of the next.)
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia('(max-width: 640px)');
    const on = () => setNarrow(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);

  const apply = useCallback((r: Rect) => {
    const svg = svgRef.current;
    if (!svg) return;
    cur.current = r;
    svg.setAttribute('viewBox', vb(r));
    const k = metresPerPx(r, svg.clientWidth);
    svg.style.setProperty('--k', k.toFixed(5));
    if (scaleBar.current) scaleBar.current.style.inlineSize = `${(10 / k).toFixed(1)}px`;
  }, []);

  // The ink: every outline that boils, registered by key.
  const ink = useRef(new Map<string, Ink>());
  const reg = useCallback<Reg>(
    (key, r, seed, amp, room) => (el) => {
      if (el) ink.current.set(key, { el, r, seed, amp, room });
      else ink.current.delete(key);
    },
    [],
  );
  const glide = useRef<{ from: Rect; to: Rect; start: number } | null>(null);
  const selRef = useRef<RoomId | null>(null);
  const bloom = useRef({ pending: false, at: -1 });
  const lastInk = useRef(-1);
  const full = useRef(false);
  const wake = useRef<(() => void) | null>(null);

  const resetInk = useCallback(() => {
    for (const m of ink.current.values()) m.el.setAttribute('d', inkRect(m.r, m.seed, { amp: m.amp }));
  }, []);

  const tier = useLiveLoop(
    drawRef,
    (s) => {
      const g = glide.current;
      if (g) {
        if (g.start < 0) g.start = s;
        const p = Math.min(1, (s - g.start) / 0.7);
        const e = ease(p);
        apply({
          x: g.from.x + (g.to.x - g.from.x) * e,
          y: g.from.y + (g.to.y - g.from.y) * e,
          w: g.from.w + (g.to.w - g.from.w) * e,
          h: g.from.h + (g.to.h - g.from.h) * e,
        });
        if (p >= 1) glide.current = null;
      }
      const gliding = glide.current !== null;
      if (!full.current) return gliding;
      if (bloom.current.pending) {
        bloom.current = { pending: false, at: s };
      }
      // the ink boils at about 15 frames a second; the chosen room's strokes shake loose for a moment, then settle
      if (s - lastInk.current < 0.75 / 15 && s >= lastInk.current) return gliding;
      lastInk.current = s;
      const swell = bloom.current.at >= 0 ? Math.max(0, 1 - (s - bloom.current.at) / 1.6) : 0;
      for (const m of ink.current.values()) {
        const boost = m.room === selRef.current ? 1 + swell * 3.5 : 1;
        m.el.setAttribute('d', inkRect(m.r, m.seed, { t: s * 0.09, amp: m.amp * boost }));
      }
      return gliding;
    },
    {
      onStill: () => {
        if (glide.current) apply(glide.current.to);
        glide.current = null;
        resetInk();
      },
      fps: 15,
      wake,
    },
  );
  full.current = tier === 'full';
  useEffect(() => {
    if (tier !== 'full') resetInk();
  }, [tier, resetInk]);

  // Choosing a room: glide the view to it (snap under Still); on a phone, slide the panned region instead.
  useEffect(() => {
    selRef.current = sel;
    bloom.current.pending = sel !== null;
    const target = viewFor(narrow ? null : sel);
    if (narrow) {
      glide.current = null;
      apply(target);
      const box = pan.current;
      const svg = svgRef.current;
      if (box && svg) {
        const r = sel ? ROOMS[sel] : null;
        const rtl = getComputedStyle(box).direction === 'rtl';
        const w = svg.clientWidth;
        const left = r
          ? ((r.x + r.w / 2 - SHEET.x) / SHEET.w) * w - box.clientWidth / 2
          : Math.max(0, ((ROOMS.hall.x - SHEET.x) / SHEET.w) * w - 24);
        const clamped = Math.max(0, Math.min(w - box.clientWidth, left));
        box.scrollTo({
          left: rtl ? -(w - box.clientWidth - clamped) : clamped,
          behavior: tier === 'still' ? 'auto' : 'smooth',
        });
      }
      return;
    }
    if (tier === 'still') {
      glide.current = null;
      apply(target);
      return;
    }
    glide.current = { from: { ...cur.current }, to: target, start: -1 };
    wake.current?.();
  }, [sel, apply, narrow, tier]);

  // Keep the stroke and type scale true to the pixel when the sheet is resized.
  useEffect(() => {
    const svg = svgRef.current;
    if (!svg || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => apply(cur.current));
    ro.observe(svg);
    apply(cur.current);
    return () => ro.disconnect();
  }, [apply]);

  const onMove = (e: React.PointerEvent<Element>) => {
    const svg = svgRef.current;
    const m = svg?.getScreenCTM();
    if (!svg || !m || !readout.current) return;
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    readout.current.textContent = `x ${p.x.toFixed(2)} m   y ${p.y.toFixed(2)} m`;
  };
  const onLeave = () => {
    if (readout.current) readout.current.textContent = 'x —   y —';
  };

  const list = new Intl.ListFormat(lang, { style: 'long', type: 'conjunction' }).format(HALL_SEATS.map(String));
  const hallSeats = HALL_SEATS.reduce((a, b) => a + b, 0);

  const rooms: { id: RoomId; title: string; bodyA: string; bodyB: string; meta: string[]; seats: string }[] = [
    {
      id: 'weighbridge',
      title: t('rooms.bridgeTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'The weighbridge' }),
      bodyA: t('rooms.max.bridgeBodyA', {
        defaultValue:
          'You come in where the lorries did, across a twenty-tonne platform scale that still reads to ten kilograms. Coats are taken here, and a glass of cold birch sap is poured while the table is finished.',
      }),
      bodyB: t('rooms.max.bridgeBodyB', {
        defaultValue: 'Fifteen minutes, standing; the bench along the wall is for anyone who would rather not.',
      }),
      meta: [
        t('rooms.bridgeMeta1', { defaultValue: '15 minutes' }),
        t('rooms.bridgeMeta2', { defaultValue: 'Step-free from the street' }),
      ],
      seats: t('rooms.max.seatsBridge', {
        defaultValue: 'No table. Everyone stands here for fifteen minutes, with one bench along the wall.',
      }),
    },
    {
      id: 'hall',
      title: t('rooms.hallTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'The foundry hall' }),
      bodyA: t('rooms.max.hallBodyA', {
        defaultValue:
          'Thirty-one metres by fourteen, under the original roof trusses and the crane rail. Six steel tables, twenty-two chairs, twenty-four bulbs at nine per cent, and one candle on each table, which is most of the light you will eat by.',
      }),
      bodyB: t('rooms.max.hallBodyB', {
        defaultValue: 'Felt baffles in the trusses mean you hear your own table and none of the others.',
      }),
      meta: [t('rooms.hallMeta1', { defaultValue: '22 covers' }), t('rooms.hallMeta2', { defaultValue: '31 × 14 m' })],
      seats: t('rooms.max.seatsHall', {
        defaultValue: '{{seats}} chairs at {{tables}} steel tables, seating {{list}}.',
        seats: hallSeats,
        tables: HALL_SEATS.length,
        list,
      }),
    },
    {
      id: 'bath',
      title: t('rooms.bathTitle', { defaultValue: 'The bath' }),
      bodyA: t('rooms.max.bathBodyA', {
        defaultValue:
          'Along the north wall, behind glass, the calcium bath is held at 4 °C and every course starts in it. The pass is beside it, 4.8 metres of heated stainless steel, and both can be seen from every chair.',
      }),
      bodyB: t('rooms.max.bathBodyB', {
        defaultValue: 'This was not the original plan; guests kept getting up to watch.',
      }),
      meta: [
        t('rooms.bathMeta1', { defaultValue: '4 °C' }),
        t('rooms.bathMeta2', { defaultValue: 'In view of every chair' }),
      ],
      seats: t('rooms.max.seatsBath', { defaultValue: 'No seats. It is in view of every chair in the hall.' }),
    },
    {
      id: 'patterns',
      title: t('rooms.patternsTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'The pattern shop' }),
      bodyA: t('rooms.max.patternsBodyA', {
        defaultValue:
          'The room where the foundry kept its bending templates, two hundred and twelve of them, still hung on the walls in the order they were last used.',
      }),
      bodyB: t('rooms.max.patternsBodyB', {
        defaultValue:
          'One steel table for up to ten, the same nine courses, its own candle and its own door to the bath.',
      }),
      meta: [
        t('rooms.patternsMeta1', { defaultValue: 'Up to 10 guests' }),
        t('rooms.patternsMeta2', { defaultValue: 'Private' }),
      ],
      seats: t('rooms.max.seatsPatterns', {
        defaultValue: 'One {{len}} m steel table for {{min}} to {{max}} guests.',
        len: fmt(SHOP_TABLE.w),
        min: DINING.patterns.min,
        max: DINING.patterns.max,
      }),
    },
  ];

  const caps = roomsCaptions(t);
  const refs = ['1', '2', '3', '4', '5', '6'];
  const rows = ['A', 'B', 'C', 'D'];
  const band = lightName(sky.light, t);
  const sunToday =
    sky.alt < 0
      ? t('rooms.max.sunBelow', {
          defaultValue: 'Today at 19:00 the sun is {{deg}}° below the horizon ({{band}}).',
          deg: deg(sky.alt),
          band,
        })
      : t('rooms.max.sunAbove', {
          defaultValue: 'Today at 19:00 the sun is {{deg}}° above the horizon ({{band}}).',
          deg: deg(sky.alt),
          band,
        });
  const sunShort =
    sky.alt < 0
      ? t('rooms.max.sunShortBelow', { defaultValue: 'Sun {{deg}}° below the horizon.', deg: deg(sky.alt) })
      : t('rooms.max.sunShortAbove', { defaultValue: 'Sun {{deg}}° above the horizon.', deg: deg(sky.alt) });
  const ticker = ROOM_ORDER.map((id) => {
    const c = CONSTELLATIONS[ROOM_CONSTELLATION[id]];
    return `${c.latin} · ${c.brightest.name} · ${signed(c.brightest.dec)}°`;
  }).join('   ✶   ');

  return (
    <div className="rp-page rp-p-rooms ro" data-tier={tier}>
      {/* ── head: the sky turns over the title ───────────────────────── */}
      <header className="ro-head">
        <Ground pic={MORE['g-sky']} className="ro-g-head" eager />
        <Shape kind="splat" seed={1301} tone="ultra" className="ro-b-head-a" paper="weave" />
        <Shape kind="burst" seed={1302} tone="crimson" className="ro-b-head-b" />
        <Shape kind="torn" seed={1303} tone="teal" className="ro-b-head-c" paper="cloth" />
        <Ink kind="scribble" seed={1304} className="ro-ink-head" />
        <div className="ro-headsky" aria-hidden="true">
          <svg className="ro-headsky-svg" viewBox="0 0 400 400" focusable="false">
            <defs>
              <clipPath id="ro-headsky-clip">
                <path d={blobPath({ seed: 1311, cx: 200, cy: 200, r: 170, roughness: 0.16, spikes: 0.06 })} />
              </clipPath>
            </defs>
            <path
              className="ro-headsky-ground"
              d={blobPath({ seed: 1311, cx: 200, cy: 200, r: 170, roughness: 0.16, spikes: 0.06 })}
            />
            <image
              className="ro-headsky-pic"
              href={srcOf(MORE.nocturne, 600)}
              x={20}
              y={20}
              width={360}
              height={360}
              preserveAspectRatio="xMidYMid slice"
              clipPath="url(#ro-headsky-clip)"
              suppressHydrationWarning
            />
            <Figure c={CONSTELLATIONS.libra} x={40} y={50} w={150} h={130} seed={1321} amp={2} />
            <Figure c={CONSTELLATIONS.aquarius} x={200} y={40} w={170} h={140} seed={1341} amp={2} />
            <Figure c={CONSTELLATIONS.fornax} x={60} y={220} w={140} h={90} seed={1361} amp={2} />
            <Figure c={CONSTELLATIONS.norma} x={230} y={220} w={110} h={120} seed={1381} amp={2} />
          </svg>
        </div>
        <Cut
          pic={PICS.coeli}
          className="ro-c-coeli"
          seed={1401}
          depth={3}
          sizes="(max-width: 640px) 44vw, 340px"
          eager
        />
        <Cut
          pic={PICS.urania}
          className="ro-c-urania"
          seed={1402}
          depth={2}
          sizes="(max-width: 640px) 26vw, 210px"
          eager
        />
        <Cut pic={PICS.ant} className="ro-c-ant" seed={1403} depth={4} sizes="(max-width: 640px) 40vw, 310px" eager />
        <Cut
          pic={PICS.goteborg}
          className="ro-c-goteborg"
          seed={1404}
          depth={1}
          sizes="(max-width: 640px) 100vw, 900px"
          eager
          rough={0.1}
        />
        <Cut
          pic={MORE.moon}
          className="ro-c-moon"
          seed={1405}
          depth={3}
          sizes="(max-width: 640px) 30vw, 220px"
          eager
          mask="burst"
        />
        <Cut
          pic={MORE.qita}
          className="ro-c-qita"
          seed={1406}
          depth={2}
          sizes="(max-width: 640px) 26vw, 190px"
          eager
          mask="torn"
        />

        <div className="ro-head-text">
          <p className="ro-kicker ro-stamp ro-stamp-head">
            <svg
              className="ro-stamp-frame"
              viewBox="0 0 100 40"
              preserveAspectRatio="none"
              aria-hidden="true"
              focusable="false"
            >
              <path d={inkRect({ x: 3, y: 3, w: 94, h: 34 }, 1501, { amp: 0.9, over: 1.2, step: 3 })} />
              <path d={inkRect({ x: 7, y: 7, w: 86, h: 26 }, 1506, { amp: 0.7, over: 0.8, step: 3 })} />
            </svg>
            {t('rooms.kicker', { defaultValue: 'The rooms' })}
          </p>
          <Field seed={1502} tone="lime" paper="lattice" className="ro-title-f" tear={1.6}>
            <h1 className="ro-title">
              <Ransom text={t('rooms.title', { defaultValue: 'Four rooms, one candle each.' })} />
            </h1>
          </Field>
          <Field seed={1503} tone="yellow" paper="ledger" className="ro-lede-f">
            <p className="ro-lede">
              {t('rooms.lede', {
                defaultValue:
                  'A weighbridge, a hall, a bath and a pattern shop: the order a lorry of steel once moved through the building, and the order you will.',
              })}
            </p>
          </Field>
          <div className="ro-note ro-skynote-f">
            <Ink kind="arrow" seed={1504} className="ro-note-arrow" />
            <p className="ro-skynote">
              {t('rooms.max.headNote', {
                defaultValue: 'Each room keeps a constellation. Each is drawn here from its real stars.',
              })}
            </p>
          </div>
        </div>
        <div className="ro-ticker" aria-hidden="true">
          <span className="ro-ticker-bg" style={{ clipPath: jitterPolygonCss({ seed: 1505, tear: 6, perSide: 30 }) }} />
          <p className="ro-ticker-run">
            <span>{ticker}</span>
            <span>{ticker}</span>
          </p>
        </div>
      </header>

      {/* ── the sheet ─────────────────────────────────────────────── */}
      <section className="ro-sheetwrap" aria-label={t('rooms.sheetTitle', { defaultValue: 'Ground floor plan' })}>
        <Ground pic={MORE['g-slab']} className="ro-g-sheet" />
        <Shape kind="torn" seed={1601} tone="orange" className="ro-b-sheet-a" paper="smudge" />
        <Shape kind="splat" seed={1602} tone="pink" className="ro-b-sheet-b" />
        <Cut
          pic={MORE.bridgedeck}
          className="ro-c-bridgedeck"
          seed={1608}
          depth={2}
          sizes="(max-width: 640px) 34vw, 240px"
          mask="torn"
        />
        <Cut
          pic={MORE.architect}
          className="ro-c-architect"
          seed={1609}
          depth={3}
          sizes="(max-width: 640px) 30vw, 220px"
          mask="burst"
        />
        <Cut pic={PICS.foundry} className="ro-c-foundry" seed={1603} depth={2} sizes="(max-width: 640px) 90vw, 900px" />
        <Cut
          pic={PICS.hevelius}
          className="ro-c-hevelius"
          seed={1604}
          depth={3}
          sizes="(max-width: 640px) 50vw, 360px"
        />
        <Cut pic={PICS.crane} className="ro-c-crane" seed={1605} depth={4} sizes="(max-width: 640px) 40vw, 350px" />
        <div className="ro-sheet">
          <span
            className="ro-sheet-bg"
            aria-hidden="true"
            style={{
              clipPath: jitterPolygonCss({ seed: 1606, tear: 1.4, perSide: 30 }),
              backgroundImage: `url(${DIR}/p-blue-900.webp)`,
            }}
          />
          <ol className="ro-refs ro-refs-top" aria-hidden="true">
            {refs.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ol>
          <ol className="ro-refs ro-refs-side" aria-hidden="true">
            {rows.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ol>
          <div
            className="ro-sheet-draw"
            ref={(el) => {
              pan.current = el;
              drawRef.current = el;
            }}
            onPointerMove={onMove}
            onPointerLeave={onLeave}
            {...(narrow
              ? {
                  role: 'region',
                  tabIndex: 0,
                  'aria-label': t('rooms.panLabel', {
                    defaultValue: 'Ground floor plan, wider than the screen. Drag or scroll sideways to move along it.',
                  }),
                }
              : {})}
          >
            <div className="ro-plan-holder">
              <PlanSky />
              <Sheet sel={sel} view={viewFor(null)} svgRef={svgRef} reg={reg} t={t} />
            </div>
            {sel ? (
              <button type="button" className="ro-whole" onClick={() => setSel(null)}>
                <span
                  className="ro-btn-shape"
                  aria-hidden="true"
                  style={{ clipPath: jitterPolygonCss({ seed: 1607, tear: 7, perSide: 16 }) }}
                />
                <span className="ro-btn-label">{t('rooms.whole', { defaultValue: 'Whole sheet' })}</span>
              </button>
            ) : null}
          </div>
          <p className="ro-pan-hint">
            <span aria-hidden="true" className="ro-pan-arrow">
              ⟷
            </span>
            {t('rooms.panHint', { defaultValue: 'Drag the plan to move it. The bar is ten metres.' })}
          </p>
          <div className="ro-titleblock">
            <Field seed={1611} tone="yellow" paper="weave" className="ro-tb-scale">
              <span className="ro-scalebar" ref={scaleBar} aria-hidden="true">
                <svg viewBox="0 0 100 10" preserveAspectRatio="none" focusable="false">
                  <path d={wobbleLine({ seed: 1612, x1: 1, y1: 5, x2: 99, y2: 5, amp: 1.2, step: 3 })} />
                  <path d={wobbleLine({ seed: 1613, x1: 1.5, y1: 0.5, x2: 1, y2: 9.5, amp: 0.4, step: 1 })} />
                  <path d={wobbleLine({ seed: 1614, x1: 50, y1: 2, x2: 50.5, y2: 8, amp: 0.4, step: 1 })} />
                  <path d={wobbleLine({ seed: 1615, x1: 98.5, y1: 0.5, x2: 99, y2: 9.5, amp: 0.4, step: 1 })} />
                </svg>
              </span>
              <span className="ro-tb-v">{t('rooms.scale10', { defaultValue: '10 m' })}</span>
            </Field>
            <Field seed={1616} tone="lime" paper="cloth" className="ro-tb-cell">
              <span className="ro-tb-k">{t('rooms.tbSheet', { defaultValue: 'Sheet' })}</span>
              <span className="ro-tb-v">{t('rooms.tbSheetVal', { defaultValue: 'A-01 · Ground floor · 1:100' })}</span>
            </Field>
            <Field seed={1617} tone="cyan" paper="smudge" className="ro-tb-cell">
              <span className="ro-tb-k">{t('rooms.tbNote', { defaultValue: 'Note' })}</span>
              <span className="ro-tb-v">
                {t('rooms.tbNoteVal', { defaultValue: 'Hall as built; other rooms indicative' })}
              </span>
            </Field>
            <div className="ro-field ro-t-violet ro-tb-cell ro-tb-read" aria-hidden="true">
              <span
                className="ro-field-bg"
                style={{ clipPath: jitterPolygonCss({ seed: 1618, tear: 2.2, perSide: 22 }) }}
              />
              <span className="ro-tb-k">{t('rooms.tbPointer', { defaultValue: 'Pointer' })}</span>
              <span className="ro-tb-v" ref={readout}>
                x — y —
              </span>
            </div>
          </div>
        </div>
      </section>

      {/* ── the four rooms ─────────────────────────────────────────── */}
      <section className="ro-rooms" aria-labelledby="ro-rooms-list">
        <h2 id="ro-rooms-list" className="ro-sr">
          {t('rooms.listTitle', { defaultValue: 'The four rooms' })}
        </h2>
        <div className="ro-cards">
          {rooms.map((room, i) => {
            const c = CONSTELLATIONS[ROOM_CONSTELLATION[room.id]];
            const notes = roomNotes(room.id, t);
            const top = highestAltitude(c.brightest.dec);
            const pic = CARD_PIC[room.id];
            const set = CARD_SET[room.id];
            const s = 1800 + i * 40;
            return (
              <article key={room.id} className={`ro-card ro-card-${i + 1}`} aria-labelledby={`ro-card-h-${room.id}`}>
                <Pieces pics={set.grounds} seed={1900 + i * 31} className="ro-g-card" flip={i % 2 === 1} />
                <span className="ro-numeral" aria-hidden="true">
                  {`0${i + 1}`}
                </span>
                <Shape
                  kind={i % 2 ? 'splat' : 'burst'}
                  seed={s + 1}
                  tone={i % 2 ? 'pink' : 'orange'}
                  className="ro-sh-card-a"
                />
                <Shape kind="torn" seed={s + 2} tone={set.d} className="ro-sh-card-b" paper={set.paper[2]} />
                <Ink kind={i % 2 ? 'scribble' : 'bolt'} seed={s + 3} className="ro-ink-card" />
                <div className="ro-card-top" aria-hidden="true">
                  <span className="ro-card-pic">
                    <span className="ro-bob">
                      <Img
                        pic={pic}
                        sizes="(max-width: 640px) 60vw, 300px"
                        style={
                          'cut' in pic && pic.cut
                            ? undefined
                            : { clipPath: polygonCss({ seed: 1810 + i, roughness: 0.16, spikes: 0.04 }) }
                        }
                      />
                    </span>
                  </span>
                  <svg className="ro-card-sky" viewBox="0 0 160 110" focusable="false">
                    <path
                      className="ro-card-sky-ground"
                      d={blobPath({
                        seed: 1820 + i,
                        cx: 80,
                        cy: 55,
                        r: 46,
                        aspect: 1.5,
                        roughness: 0.22,
                        spikes: 0.06,
                      })}
                    />
                    <Figure c={c} x={12} y={8} w={136} h={94} seed={1830 + i * 20} amp={1.4} />
                  </svg>
                  <span className="ro-card-latin">{c.latin}</span>
                </div>
                <p className="ro-no">
                  <Curve
                    id={`ro-no-${room.id}`}
                    text={t('rooms.roomNo', { defaultValue: 'Room {{n}} of four', n: i + 1 })}
                    seed={s + 4}
                    className="ro-no-curve"
                  />
                </p>
                <h3 className="ro-card-h" id={`ro-card-h-${room.id}`}>
                  <button
                    type="button"
                    className="ro-pick"
                    aria-pressed={sel === room.id}
                    onClick={() => setSel(sel === room.id ? null : room.id)}
                  >
                    <span
                      className="ro-btn-shape"
                      aria-hidden="true"
                      style={{ clipPath: jitterPolygonCss({ seed: 1840 + i, tear: 5, perSide: 18 }) }}
                    />
                    <span className="ro-btn-label">
                      <Ransom text={room.title} />
                    </span>
                    <span className="ro-pick-state" aria-hidden="true">
                      {sel === room.id ? '★' : '☆'}
                    </span>
                  </button>
                </h3>
                <Field seed={s + 5} tone={set.a} paper={set.paper[0]} className="ro-slip ro-body-a">
                  <span className="ro-float" aria-hidden="true" style={{ shapeOutside: FLOAT_SHAPE }}>
                    <Img pic={set.float} sizes="150px" />
                  </span>
                  <p className="ro-body">{room.bodyA}</p>
                </Field>
                <Mid pic={set.mid} className="ro-m-a" seed={s + 6} mask={i % 2 ? 'torn' : 'blob'} />
                <Field seed={s + 7} tone={set.b} paper={set.paper[1]} className="ro-slip ro-body-b">
                  <p className="ro-body ro-body-big">{room.bodyB}</p>
                </Field>
                <p className="ro-meta">
                  <span className="ro-tag">
                    <span
                      className="ro-tag-bg"
                      aria-hidden="true"
                      style={{ clipPath: tagCss(s + 8), ...paperBg('weave') }}
                    />
                    <span
                      className="ro-tag-hole"
                      aria-hidden="true"
                      style={{ clipPath: splatCss({ seed: s + 9, fingers: 7 }) }}
                    />
                    <bdi>{room.meta[0]}</bdi>
                  </span>{' '}
                  <span className="ro-stamp">
                    <svg
                      className="ro-stamp-frame"
                      viewBox="0 0 100 40"
                      preserveAspectRatio="none"
                      aria-hidden="true"
                      focusable="false"
                    >
                      <path d={inkRect({ x: 3, y: 3, w: 94, h: 34 }, s + 10, { amp: 0.9, over: 1.2, step: 3 })} />
                      <path d={inkRect({ x: 7, y: 7, w: 86, h: 26 }, s + 11, { amp: 0.7, over: 0.8, step: 3 })} />
                    </svg>
                    <bdi>{room.meta[1]}</bdi>
                  </span>
                </p>
                <Mid pic={set.row[0]} className="ro-m-b" seed={s + 12} mask="burst" />
                <Mid pic={set.row[1]} className="ro-m-c" seed={s + 13} mask="splat" />
                <dl className="ro-facts ro-facts-1">
                  <Field seed={s + 14} tone={set.c} paper={set.paper[2]} className="ro-slip ro-fact ro-fact-sky">
                    <dt>{t('rooms.max.factConstellation', { defaultValue: 'Constellation' })}</dt>
                    <dd>
                      <strong lang="la">{c.latin}</strong>. {notes.why}
                    </dd>
                  </Field>
                  <div className="ro-fact ro-note">
                    <Ink kind="arrow" seed={s + 15} className="ro-note-arrow" />
                    <dt>{t('rooms.max.factStar', { defaultValue: 'Its brightest star' })}</dt>
                    <dd>
                      {top >= 0
                        ? t('rooms.max.starClimbs', {
                            defaultValue: '{{star}} climbs at most {{deg}}° over Göteborg.',
                            star: c.brightest.name,
                            deg: deg(top),
                          })
                        : t('rooms.max.starNever', {
                            defaultValue:
                              '{{star}} stays {{deg}}° below Göteborg’s horizon at its highest. It never rises here.',
                            star: c.brightest.name,
                            deg: deg(top),
                          })}
                    </dd>
                  </div>
                  <div className="ro-fact ro-balloon">
                    <span
                      className="ro-balloon-bg"
                      aria-hidden="true"
                      style={{ clipPath: balloonCss(s + 16), ...paperBg(set.paper[0]) }}
                    />
                    <dt>{t('rooms.max.factAcoustics', { defaultValue: 'Acoustics' })}</dt>
                    <dd>{notes.acoustics}</dd>
                  </div>
                </dl>
                <Mid pic={set.row2[0]} className="ro-m-d" seed={s + 17} mask="torn" />
                <Mid pic={set.row2[1]} className="ro-m-e" seed={s + 18} mask="blob" />
                <dl className="ro-facts ro-facts-2">
                  <div className="ro-fact ro-price">
                    <span
                      className="ro-price-bg"
                      aria-hidden="true"
                      style={{ clipPath: priceCss(s + 19), ...paperBg('lattice') }}
                    />
                    <dt>{t('rooms.max.factSeats', { defaultValue: 'Seats' })}</dt>
                    <dd>{room.seats}</dd>
                  </div>
                  <Field seed={s + 20} tone={set.d} paper={set.paper[1]} className="ro-slip ro-fact ro-fact-light">
                    <dt>{t('rooms.max.factLight', { defaultValue: 'At seven tonight' })}</dt>
                    <dd>
                      <span suppressHydrationWarning>{sunShort}</span> {sky.alt >= 0 ? notes.lightUp : notes.lightDown}
                    </dd>
                  </Field>
                  <div className="ro-fact ro-index">
                    <span
                      className="ro-index-bg"
                      aria-hidden="true"
                      style={{
                        clipPath: jitterPolygonCss({ seed: s + 21, tear: 1.2, perSide: 20 }),
                        ...paperBg('ledger'),
                      }}
                    />
                    <dt>{t('rooms.max.factHistory', { defaultValue: 'History' })}</dt>
                    <dd>{notes.history}</dd>
                  </div>
                </dl>
                <p className="ro-cap">
                  <span className="ro-cap-tape" aria-hidden="true" style={{ clipPath: tapeCss({ seed: s + 22 }) }} />
                  {caps[CARD_CAP[room.id]]}
                </p>
                <Cut pic={set.fg[0]} className="ro-c-fg-a" seed={s + 23} depth={3} sizes="180px" />
                <Cut pic={set.fg[1]} className="ro-c-fg-b" seed={s + 24} depth={4} sizes="180px" mask="splat" />
              </article>
            );
          })}
        </div>
      </section>

      {/* ── seven in the evening ──────────────────────────────────────── */}
      <section className="ro-seven" aria-labelledby="ro-seven-h">
        <Ground pic={MORE['g-sunset']} className="ro-g-seven" />
        <span className="ro-numeral ro-numeral-sun" aria-hidden="true" suppressHydrationWarning>
          {`${signed(sky.alt)}°`}
        </span>
        <Shape kind="burst" seed={1900} tone="yellow" className="ro-sh-seven-a" paper="cloth" />
        <Ink kind="ribbon" seed={1907} className="ro-ink-seven" />
        <Cut pic={PICS.trifid} className="ro-c-trifid" seed={1902} depth={2} sizes="(max-width: 640px) 50vw, 260px" />
        <Cut
          pic={PICS.arateum}
          className="ro-c-arateum"
          seed={1903}
          depth={4}
          sizes="(max-width: 640px) 60vw, 560px"
          mask="torn"
        />
        <Cut pic={PICS.quartz} className="ro-c-quartz" seed={1904} depth={3} sizes="230px" />
        <Cut
          pic={MORE.moonrise}
          className="ro-c-moonrise"
          seed={1908}
          depth={1}
          sizes="(max-width: 640px) 50vw, 360px"
          mask="burst"
        />
        <Cut
          pic={MORE.nocturne}
          className="ro-c-nocturne"
          seed={1909}
          depth={2}
          sizes="(max-width: 640px) 50vw, 320px"
          mask="splat"
        />
        <div className="ro-seven-text">
          <p className="ro-kicker ro-seven-kick">
            <Curve
              id="ro-seven-curve"
              text={t('rooms.max.sevenKicker', { defaultValue: 'Seven in the evening' })}
              seed={1905}
              className="ro-seven-curve"
              lift={22}
            />
          </p>
          <Field seed={1910} tone="lime" paper="lattice" className="ro-slip ro-frag ro-frag-h">
            <h2 id="ro-seven-h" className="ro-h2">
              <Ransom text={t('rooms.max.sevenTitle', { defaultValue: 'The light the rooms open into.' })} />
            </h2>
          </Field>
          <Field seed={1911} tone="yellow" paper="weave" className="ro-slip ro-frag ro-frag-today">
            <p className="ro-seven-today" suppressHydrationWarning>
              {sunToday}
            </p>
          </Field>
          <Mid pic={MORE.haystacks} className="ro-m-seven" seed={1912} mask="torn" />
          <Field seed={1913} tone="cyan" paper="smudge" className="ro-slip ro-frag ro-frag-year">
            <p>
              {t('rooms.max.sevenYear', {
                defaultValue:
                  'At 19:00 on 21 June it stands {{june}}° above the horizon; on 21 December, {{dec}}° below.',
                june: deg(sky.june),
                dec: deg(sky.december),
              })}
            </p>
          </Field>
          <Mid pic={MORE.sundial} className="ro-m-seven-b" seed={1915} mask="burst" />
          <div className="ro-frag ro-index ro-frag-method">
            <span
              className="ro-index-bg"
              aria-hidden="true"
              style={{ clipPath: jitterPolygonCss({ seed: 1914, tear: 1.2, perSide: 20 }), ...paperBg('ledger') }}
            />
            <p className="ro-method">
              {t('rooms.max.sevenMethod', {
                defaultValue:
                  'Computed for Gustaf Adolfs torg, 57.71° N, 11.97° E, with NOAA’s solar position equations, in Stockholm time, without refraction.',
              })}
            </p>
          </div>
        </div>
        <Field seed={1906} tone="violet" className="ro-sun-f" as="figure">
          <SunChart sky={sky} deg={(n) => signed(n)} t={t} />
        </Field>
      </section>

      {/* ── the materials schedule ──────────────────────────────────── */}
      <section className="ro-sched" aria-labelledby="ro-room">
        <svg className="ro-clips" width="0" height="0" aria-hidden="true" focusable="false">
          <defs>
            {[0, 1, 2, 3].map((i) => (
              <clipPath key={i} id={`ro-torn-${i}`} clipPathUnits="objectBoundingBox">
                <path d={tornClip(2001 + i)} />
              </clipPath>
            ))}
          </defs>
        </svg>
        <Ground pic={MORE['g-news']} className="ro-g-sched" clip={SCHED_CLIP[0]} />
        <Ground pic={MORE['g-slab']} className="ro-g-sched ro-g-sched-2" clip={SCHED_CLIP[1]} />
        <Ground pic={MORE['g-map']} className="ro-g-sched ro-g-sched-3" clip={SCHED_CLIP[2]} />
        <Cut
          pic={PICS.erdrinde}
          className="ro-c-erdrinde"
          seed={2010}
          depth={1}
          sizes="(max-width: 640px) 100vw, 960px"
          rough={0.12}
        />
        <Cut pic={PICS.arduino} className="ro-c-arduino" seed={2011} depth={3} sizes="(max-width: 640px) 90vw, 820px" />
        <Cut
          pic={MORE.plants}
          className="ro-c-plants"
          seed={2013}
          depth={2}
          sizes="(max-width: 640px) 40vw, 260px"
          mask="burst"
        />
        <Cut
          pic={MORE.kasuga}
          className="ro-c-kasuga"
          seed={2014}
          depth={3}
          sizes="(max-width: 640px) 40vw, 240px"
          mask="torn"
        />
        <Shape kind="splat" seed={2015} tone="mint" className="ro-sh-sched-a" />
        <Cut pic={PICS.needles} className="ro-c-needles" seed={1703} depth={3} sizes="160px" />
        <p className="ro-kicker ro-vert">
          {t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}
        </p>
        <h2 id="ro-room" className="ro-h2 ro-fill">
          {t('room.title', { defaultValue: 'The room, scheduled.' })}
        </h2>
        <Mid pic={MORE.gardini} className="ro-m-sched" seed={2016} mask="splat" />
        <Field seed={2012} tone="lavender" paper="smudge" className="ro-slip ro-sched-head">
          <p className="ro-sched-lede">
            {t('room.lede', {
              defaultValue:
                'Everything in the hall was either here in 1963 or chosen to admit that it was not. Nothing is distressed and nothing pretends.',
            })}
          </p>
        </Field>
        <table className="ro-table" role="table">
          <caption className="ro-sr">
            {t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}
          </caption>
          <thead role="rowgroup">
            <tr role="row">
              <th scope="col" role="columnheader">
                {t('room.ref', { defaultValue: 'Ref' })}
              </th>
              <th scope="col" role="columnheader">
                {t('room.element', { defaultValue: 'Element' })}
              </th>
              <th scope="col" role="columnheader">
                {t('room.spec', { defaultValue: 'Specification' })}
              </th>
            </tr>
          </thead>
          <tbody role="rowgroup">
            {MATERIAL_REFS.map((ref, i) => {
              const m = materialText(ref, t);
              const rp = ROW_PICS[i % ROW_PICS.length]!;
              return (
                <tr
                  key={ref}
                  role="row"
                  className={`ro-row ro-row-${i % 6}`}
                  style={{ '--row-pic': `url(${srcOf(rp, rp.widths[0]!)})` } as CSSProperties}
                >
                  <td role="cell" className="ro-ref" style={paperBg(i % 2 ? 'weave' : 'cloth')}>
                    {ref}
                  </td>
                  <th scope="row" role="rowheader" style={paperBg('lattice')}>
                    {m.element}
                  </th>
                  <td role="cell" style={paperBg(i % 2 ? 'ledger' : 'smudge')}>
                    {m.spec}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>

      {/* ── closing ─────────────────────────────────────────────────── */}
      <footer className="ro-foot">
        <Ground pic={MORE['g-aurora']} className="ro-g-foot" />
        <Cut pic={PICS.serpent} className="ro-c-serpent" seed={2102} depth={2} sizes="(max-width: 640px) 70vw, 640px" />
        <Cut
          pic={MORE.milky}
          className="ro-c-milky"
          seed={2103}
          depth={3}
          sizes="(max-width: 640px) 44vw, 300px"
          mask="burst"
        />
        <Cut
          pic={MORE.specimen}
          className="ro-c-specimen"
          seed={2104}
          depth={1}
          sizes="(max-width: 640px) 40vw, 280px"
          mask="torn"
        />
        <Shape kind="burst" seed={2105} tone="crimson" className="ro-sh-foot-a" />
        <svg ref={strokeUnit} className="ro-foot-sky" viewBox="0 0 300 200" aria-hidden="true" focusable="false">
          <Figure
            c={CONSTELLATIONS.norma}
            x={20}
            y={20}
            w={120}
            h={150}
            seed={2111}
            amp={2}
            starScale={1.3}
            className="ro-drift ro-drift-2"
          />
          <Figure
            c={CONSTELLATIONS.libra}
            x={150}
            y={30}
            w={140}
            h={140}
            seed={2131}
            amp={2}
            starScale={1.3}
            className="ro-drift ro-drift-3"
          />
        </svg>
        <Field seed={2141} tone="ultra" paper="cloth" className="ro-closing-f">
          <p className="ro-closing">
            <Ransom text={t('rooms.closingLine', { defaultValue: 'The pattern shop seats ten.' })} />
          </p>
        </Field>
        <div className="ro-foot-links">
          <RrLink to="/rebar-rutabaga/private-dining" className="ro-btn ro-btn-solid">
            <span
              className="ro-btn-shape"
              aria-hidden="true"
              style={{ clipPath: jitterPolygonCss({ seed: 2151, tear: 7, perSide: 16 }) }}
            />
            <span className="ro-btn-label">{t('rooms.closingPrivate', { defaultValue: 'Private dining' })}</span>
          </RrLink>
          <RrLink to="/rebar-rutabaga/reservations" className="ro-btn">
            <span
              className="ro-btn-shape"
              aria-hidden="true"
              style={{ clipPath: jitterPolygonCss({ seed: 2152, tear: 7, perSide: 16 }) }}
            />
            <span className="ro-btn-label">{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
          </RrLink>
        </div>
      </footer>
    </div>
  );
}

/** A torn strip as a clip path in object-bounding-box units (0..1), for the schedule's cells. */
function tornClip(seed: number): string {
  // jitterPolygonCss gives percentages; read them back into 0..1 pairs.
  const css = jitterPolygonCss({ seed, tear: 3, perSide: 24 });
  const pts = [...css.matchAll(/(-?[\d.]+)% (-?[\d.]+)%/g)].map(
    (m) => [Number(m[1]) / 100, Number(m[2]) / 100] as const,
  );
  return pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${x.toFixed(4)} ${y.toFixed(4)}`).join('') + 'Z';
}
