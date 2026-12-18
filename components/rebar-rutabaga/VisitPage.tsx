/**
 * Visit, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Visit"): a travel-poster
 * wall. Harbour photochroms, steamship and railway posters, old maps of Göteborg, a tram ticket, migrating swallows,
 * Hiroshige's ferries, trade cards, a scarab and the northern lights from orbit are pasted three deep (toned
 * backgrounds, posters, cut-outs at the slip edges) in sea green, coral, sunflower, navy and fuchsia, fought by
 * tangerine, cobalt, lime, lilac, oxblood and mint. Words sit on paper and newsprint scans, never on a picture.
 *
 * It keeps everything the plain page had: the oversized address, the live sign in Stockholm time (text first), the
 * standing hours, the you-are-here street plan with arrows marching to the door, the taxi, parking and telephone
 * facts, the four pictogram panels, and the closing line with the booking link. It adds the Västtrafik stops with
 * their lines and walking times, the car parks and the congestion tax, the landmarks a short walk away, tonight's
 * sunset (computed, `lib/rebar-rutabaga/visit-sun.ts`) and a note for each season. Sources: `sources/visit.md`.
 *
 * Motion. At rest, CSS: posters flap and peel in the wind off the river, swallows cross the head, the departures
 * board crawls. On scroll, a CSS scroll-driven animation unrolls the street plan from its top edge. The chevrons
 * march along the wobbling route as compositor animations (`chevronKeyframes`, full tier only). The server renders the still
 * composition with the sign for the render time; the client keeps it current. Under Still nothing moves and nothing
 * is hidden.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode, RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { clockText, statusAt, stockholmNow } from '@/lib/rebar-rutabaga/hours';
import type { Status, Ymd } from '@/lib/rebar-rutabaga/hours';
import { seasonAt, type Season, type SeasonEvent } from '@/lib/rebar-rutabaga/home-almanac';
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
  starburstPath,
  tapeCss,
  tornRectPath,
  wobbleLine,
  type Pt,
} from '@/lib/rebar-rutabaga/organic';
import { seasonSunset, sunsetTonight } from '@/lib/rebar-rutabaga/visit-sun';
import { LANDMARKS, PARKING, STOPS, metresFrom, walkMinutes, type Mode } from '@/lib/rebar-rutabaga/visit-way';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { landmarkText, modeName, seasonName, seasonNote, seasonSunLine, visitCaptions, type VisitPic } from './visit-copy';
import { RrLink } from './shared';
import { useMotionTier } from './motion/useLiveLoop';

/** The words on the sign for a status. Text first: the state is never only a colour. */
function signText(
  s: Status | null,
  t: TFunction<'c-rebar-rutabaga'>,
  dayName: (d: Ymd) => string,
): { main: string; sub: string } {
  if (!s) {
    return {
      main: t('visit.signStanding', { defaultValue: 'Doors {{a}} and {{b}}', a: '17:15', b: '20:30' }),
      sub: t('visit.signStandingSub', { defaultValue: 'Wednesday to Saturday' }),
    };
  }
  switch (s.kind) {
    case 'before':
      return {
        main: t('visit.signBefore', { defaultValue: 'Doors {{time}} tonight', time: clockText(s.doors) }),
        sub: t('visit.signBeforeSub', { defaultValue: 'Open today' }),
      };
    case 'doors':
      return {
        main: t('visit.signDoors', { defaultValue: 'Doors open now' }),
        sub: t('visit.signDoorsSub', { defaultValue: 'Seating at {{time}}', time: clockText(s.start) }),
      };
    case 'seating':
      return s.next === null
        ? {
            main: t('visit.signOpenLast', { defaultValue: 'Open now' }),
            sub: t('visit.signOpenLastSub', { defaultValue: 'Second seating under way' }),
          }
        : {
            main: t('visit.signOpen', { defaultValue: 'Open now' }),
            sub: t('visit.signOpenSub', { defaultValue: 'Second seating {{time}}', time: clockText(s.next) }),
          };
    case 'done':
      return {
        main: t('visit.signDone', { defaultValue: 'Closed for tonight' }),
        sub: t('visit.signNext', {
          defaultValue: 'Next doors {{day}} {{time}}',
          day: dayName(s.next),
          time: clockText(s.doors),
        }),
      };
    case 'private':
      return {
        main: t('visit.signPrivate', { defaultValue: 'Closed today: Tuesdays are private dining' }),
        sub: t('visit.signNext', {
          defaultValue: 'Next doors {{day}} {{time}}',
          day: dayName(s.next),
          time: clockText(s.doors),
        }),
      };
    case 'closed': {
      const why =
        s.reason === 'july'
          ? t('visit.signJuly', { defaultValue: 'Closed for July' })
          : s.reason === 'midsummer'
            ? t('visit.signMidsummer', { defaultValue: 'Closed for midsummer' })
            : s.reason === 'winter'
              ? t('visit.signWinter', { defaultValue: 'Closed until 8 January' })
              : t('visit.signShut', { defaultValue: 'Closed today' });
      return {
        main: why,
        sub: t('visit.signNext', {
          defaultValue: 'Next doors {{day}} {{time}}',
          day: dayName(s.next),
          time: clockText(s.doors),
        }),
      };
    }
  }
}

// ── shapes ───────────────────────────────────────────────────────────────

const pctPoly = (pts: readonly Pt[]) => `polygon(${pts.map(([x, y]) => `${x.toFixed(1)}% ${y.toFixed(1)}%`).join(', ')})`;

/** A closed outline in percentages whose every edge is broken into `k` wandering steps: no edge runs true. */
function jagged(corners: readonly Pt[], seed: number, amp = 1.4, k = 9): string {
  const r = rng(seed);
  const out: Pt[] = [];
  corners.forEach(([ax, ay], i) => {
    const [bx, by] = corners[(i + 1) % corners.length]!;
    for (let j = 0; j < k; j++) {
      const f = j / k;
      const edge = j === 0 ? 0 : 1;
      out.push([ax + (bx - ax) * f + (r() - 0.5) * amp * edge, ay + (by - ay) * f + (r() - 0.5) * amp * edge]);
    }
  });
  return pctPoly(out);
}

/** A luggage tag: a pointed end on the inline-start side, the eyelet a ragged bite. */
const tagCss = (seed: number) =>
  jagged(
    [
      [0, 50],
      [9, 2],
      [100, 0],
      [99, 100],
      [9, 98],
    ],
    seed,
    1.6,
    8,
  );

/** A ticket with nipped corners and a punched notch halfway along each long side. */
const ticketCss = (seed: number) =>
  jagged(
    [
      [4, 0],
      [96, 1],
      [100, 8],
      [99, 44],
      [95, 50],
      [100, 56],
      [100, 92],
      [96, 100],
      [3, 99],
      [0, 92],
      [1, 56],
      [5, 50],
      [0, 44],
      [0, 8],
    ],
    seed,
    1.1,
    5,
  );

/** A shield for the enamel sign: wide top, a pointed foot. */
const shieldCss = (seed: number) =>
  jagged(
    [
      [2, 3],
      [50, 0],
      [98, 4],
      [100, 70],
      [52, 100],
      [0, 72],
    ],
    seed,
    1.4,
    10,
  );

type Shape = 'torn' | 'rag' | 'blob' | 'burst' | 'splat' | 'tape' | 'tag' | 'ticket' | 'shield';

function shapeCss(shape: Shape, seed: number): string {
  switch (shape) {
    case 'torn':
      return jitterPolygonCss({ seed, tear: 2.4, perSide: 20 });
    case 'rag':
      return jitterPolygonCss({ seed, tear: 9, perSide: 20 });
    case 'blob':
      return polygonCss({ seed, roughness: 0.18, spikes: 0.03 });
    case 'burst':
      return starburstCss({ seed, rays: 18, inner: 0.78, jitter: 0.18 });
    case 'splat':
      return splatCss({ seed, fingers: 6 });
    case 'tape':
      return tapeCss({ seed });
    case 'tag':
      return tagCss(seed);
    case 'ticket':
      return ticketCss(seed);
    case 'shield':
      return shieldCss(seed);
  }
}

type PaperKind = 'cream' | 'news' | 'pink' | 'mint' | 'sun' | 'navy';

/**
 * A slip of paper behind words: a scan toned into one of the palette's papers (never a flat fill), cut to a shape.
 * Decorative: the words are its sibling, so links and focus rings are never clipped.
 */
function Paper({ kind, shape, seed, className }: { kind: PaperKind; shape: Shape; seed: number; className?: string }) {
  return <span aria-hidden="true" className={`rv-paper rv-paper-${kind} ${className ?? ''}`} style={{ clipPath: shapeCss(shape, seed) }} />;
}

// ── pictures ─────────────────────────────────────────────────────────────

const DIR = '/rebar-rutabaga/collage/visit';

type PicName =
  | VisitPic
  | 'balloon'
  | 'situation'
  | 'pipit'
  | 'swallow'
  | 'stockholm'
  | 'seashell'
  | 'greateastern'
  | 'poppy'
  | 'eddystone'
  | 'caleuro'
  | 'hinriksberg'
  | 'fishfleet'
  | 'corbiere'
  | 'kungstradgarden'
  | 'floatingdock'
  | 'atlascard'
  | 'murielcard'
  | 'reckoning'
  | 'prussia'
  | 'janetudor'
  | 'maisaka'
  | 'mishima'
  | 'amsteamship'
  | 'herringnet'
  | 'clouds'
  | 'scarab'
  | 'zodiaque'
  | 'vulture'
  | 'collioure'
  | 'chicagoplan'
  | 'handkerchief'
  | 'baltic'
  | 'earthobs'
  | 'inkwash'
  | 'york'
  | 'feldspar'
  | 'amethyst'
  | 'kiteboy'
  | 'swallowa'
  | 'swallowb'
  | 'swallowc'
  | 'swallowd'
  | 'hydrangea'
  | 'fleuve'
  | 'duck'
  | 'shrike'
  | 'dividers'
  | 'station'
  | 'racer'
  | 'landsunset';

/** Each picture: its two output widths, the height of the larger, and whether it is cut out (alpha). */
const PICS: Record<PicName, { w: readonly [number, number]; h: number; cut: boolean }> = {
  packhus: { w: [380, 760], h: 400, cut: false },
  hamngatorne: { w: [600, 1200], h: 900, cut: false },
  gustavadolf: { w: [320, 640], h: 424, cut: false },
  lindholmen: { w: [300, 600], h: 541, cut: false },
  calypso: { w: [280, 560], h: 525, cut: false },
  boattrain: { w: [260, 520], h: 723, cut: false },
  jamaica: { w: [260, 520], h: 654, cut: false },
  balloon: { w: [210, 420], h: 720, cut: false },
  ticket: { w: [180, 360], h: 948, cut: true },
  map1755: { w: [600, 1200], h: 1271, cut: false },
  situation: { w: [600, 1200], h: 993, cut: false },
  geese: { w: [360, 720], h: 328, cut: false },
  pipit: { w: [180, 360], h: 309, cut: true },
  swallow: { w: [180, 360], h: 273, cut: true },
  aurora: { w: [600, 1200], h: 480, cut: false },
  stockholm: { w: [450, 900], h: 912, cut: false },
  seashell: { w: [180, 360], h: 425, cut: true },
  greateastern: { w: [320, 640], h: 450, cut: false },
  poppy: { w: [180, 360], h: 503, cut: true },
  eddystone: { w: [210, 420], h: 505, cut: false },
  timetable: { w: [450, 900], h: 663, cut: false },
  caleuro: { w: [280, 560], h: 588, cut: false },
  farewell: { w: [280, 560], h: 519, cut: false },
  hinriksberg: { w: [280, 560], h: 508, cut: false },
  fishfleet: { w: [280, 560], h: 503, cut: false },
  storacanal: { w: [280, 560], h: 513, cut: false },
  poseidon: { w: [280, 560], h: 400, cut: false },
  corbiere: { w: [320, 640], h: 449, cut: false },
  kungstradgarden: { w: [320, 640], h: 433, cut: false },
  floatingdock: { w: [280, 560], h: 521, cut: false },
  atlascard: { w: [230, 460], h: 316, cut: false },
  murielcard: { w: [230, 460], h: 329, cut: false },
  reckoning: { w: [320, 640], h: 470, cut: false },
  prussia: { w: [180, 360], h: 536, cut: false },
  janetudor: { w: [320, 640], h: 498, cut: false },
  mitsuke: { w: [320, 640], h: 478, cut: false },
  maisaka: { w: [320, 640], h: 468, cut: false },
  mishima: { w: [320, 640], h: 410, cut: false },
  amsteamship: { w: [380, 760], h: 375, cut: false },
  gull: { w: [180, 360], h: 433, cut: true },
  herringnet: { w: [380, 760], h: 421, cut: false },
  clouds: { w: [450, 900], h: 739, cut: false },
  scarab: { w: [180, 360], h: 470, cut: true },
  zodiaque: { w: [260, 520], h: 698, cut: false },
  vulture: { w: [180, 360], h: 513, cut: true },
  collioure: { w: [320, 640], h: 400, cut: false },
  chicagoplan: { w: [450, 900], h: 1145, cut: false },
  handkerchief: { w: [380, 760], h: 648, cut: false },
  baltic: { w: [450, 900], h: 479, cut: false },
  earthobs: { w: [450, 900], h: 479, cut: false },
  inkwash: { w: [380, 760], h: 637, cut: false },
  york: { w: [450, 900], h: 449, cut: false },
  feldspar: { w: [180, 360], h: 405, cut: true },
  amethyst: { w: [180, 360], h: 291, cut: true },
  kiteboy: { w: [380, 760], h: 293, cut: false },
  swallowa: { w: [180, 360], h: 292, cut: true },
  swallowb: { w: [180, 360], h: 241, cut: true },
  swallowc: { w: [180, 360], h: 264, cut: true },
  swallowd: { w: [180, 360], h: 220, cut: true },
  hydrangea: { w: [320, 640], h: 437, cut: false },
  fleuve: { w: [180, 360], h: 204, cut: true },
  duck: { w: [180, 360], h: 430, cut: true },
  shrike: { w: [180, 360], h: 468, cut: true },
  dividers: { w: [180, 360], h: 305, cut: true },
  brewer: { w: [380, 760], h: 547, cut: false },
  station: { w: [320, 640], h: 354, cut: false },
  racer: { w: [380, 760], h: 463, cut: false },
  landsunset: { w: [450, 900], h: 552, cut: false },
};

/**
 * Where a loose picture sits in its section: inline-start and block-start offsets and width as percentages of the
 * section (desktop, then phone), and a turn in degrees. Written as custom properties; `rr-visit.css` reads them.
 */
type Place = readonly [x: number, y: number, w: number, mx: number, my: number, mw: number, rot: number];

const placeStyle = ([x, y, w, mx, my, mw, rot]: Place): CSSProperties =>
  ({ '--x': `${x}%`, '--y': `${y}%`, '--w': `${w}%`, '--mx': `${mx}%`, '--my': `${my}%`, '--mw': `${mw}%`, '--r': `${rot}deg` }) as CSSProperties;

function Img({ name, sizes, eager, mask }: { name: PicName; sizes: string; eager?: boolean; mask?: string }) {
  const p = PICS[name];
  return (
    <img
      src={`${DIR}/${name}-${p.w[0]}.webp`}
      srcSet={`${DIR}/${name}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${name}-${p.w[1]}.webp ${p.w[1]}w`}
      sizes={sizes}
      width={p.w[1]}
      height={p.h}
      alt=""
      loading={eager ? 'eager' : 'lazy'}
      decoding="async"
      style={mask ? { clipPath: mask } : undefined}
    />
  );
}

/** A loose picture in a section's collage: background, middle or foreground layer. Decorative. */
function Loose({
  name,
  at,
  layer,
  seed,
  shape,
  eager,
  motion,
}: {
  name: PicName;
  at: Place;
  layer: 'mid' | 'cut';
  seed: number;
  shape?: Shape;
  eager?: boolean;
  motion?: 'flap' | 'peel' | 'bob' | 'drift';
}) {
  const p = PICS[name];
  const mask = p.cut ? undefined : shapeCss(shape ?? 'torn', seed);
  return (
    <span className={`rv-loose rv-${layer}${motion ? ` rv-m-${motion}` : ''}`} style={placeStyle(at)} aria-hidden="true">
      <span className="rv-move">
        <Img name={name} sizes="(max-width: 640px) 40vw, 18vw" eager={eager} mask={mask} />
      </span>
    </span>
  );
}

/** A captioned picture in the flow of a section: the picture is decorative, the caption sits on a paper slip. */
function Poster({
  name,
  seed,
  caption,
  className,
  shape = 'torn',
  paper = 'news',
  capShape = 'tape',
  eager,
}: {
  name: VisitPic;
  seed: number;
  caption: string;
  className?: string;
  shape?: Shape;
  paper?: PaperKind;
  capShape?: Shape;
  eager?: boolean;
}) {
  const p = PICS[name];
  return (
    <figure className={`rv-poster ${className ?? ''}`}>
      <span className="rv-poster-pic" aria-hidden="true">
        <Img name={name} sizes="(max-width: 640px) 80vw, 30vw" eager={eager} mask={p.cut ? undefined : shapeCss(shape, seed)} />
      </span>
      <figcaption className="rv-cap">
        {/* the slip casts the poster's shadow from a box of its own: see .rv-cast */}
        <span className="rv-cast" aria-hidden="true">
          <Paper kind={paper} shape={capShape} seed={seed + 900} />
        </span>
        <span dir="auto">{caption}</span>
      </figcaption>
    </figure>
  );
}

/** The pictures the background walls are pasted from: the busiest of the set, so a wall never reads as flat colour. */
const WALL_POOL: readonly PicName[] = [
  'hamngatorne', 'situation', 'map1755', 'stockholm', 'timetable', 'chicagoplan', 'handkerchief', 'herringnet', 'inkwash',
  'zodiaque', 'amsteamship', 'greateastern', 'calypso', 'farewell', 'storacanal', 'lindholmen', 'hinriksberg', 'fishfleet',
  'racer', 'brewer', 'mishima', 'maisaka', 'mitsuke', 'collioure', 'janetudor', 'reckoning', 'kungstradgarden', 'gustavadolf',
  'packhus', 'station', 'floatingdock', 'caleuro', 'kiteboy', 'corbiere', 'poseidon', 'boattrain', 'jamaica', 'eddystone', 'prussia', 'atlascard', 'murielcard',
];
const WALL_CELLS = 72;

/**
 * The back layer of a section: a fly-posted wall. Posters of very different sizes (a big one is three or four times a
 * small one) pasted at scattered points, each turned its own way and torn its own way (`.rv-wc-0` to `-7` in
 * rr-visit.css: whole sheets, sheets with a corner or half torn away so the poster beneath shows), some with a peeled
 * corner. Positions follow a golden-ratio scatter across and an even, jittered fall down, so no two share a row or
 * column line. Decorative, and lazy below the first screen.
 */
function Wall({ seed, eager = 0, n = WALL_CELLS }: { seed: number; eager?: number; n?: number }) {
  const cells = useMemo(() => {
    const r = rng(seed * 977 + 3);
    return Array.from({ length: n }, (_, i) => {
      const big = r() < 0.2;
      const w = big ? 32 + r() * 18 : 11 + r() * 15;
      const cx = ((i * 0.6180339887 + seed * 0.137) % 1) * 112 - 6;
      const y = ((i + r() * 1.6 - 0.6) / n) * 100 - 3;
      return {
        name: WALL_POOL[(seed * 7 + i * 5) % WALL_POOL.length]!,
        style: {
          '--x': `${(cx - w / 2).toFixed(1)}%`,
          '--y': `${y.toFixed(1)}%`,
          '--w': `${w.toFixed(1)}%`,
          '--mx': `${(cx - Math.min(96, w * 2.3) / 2).toFixed(1)}%`,
          '--mw': `${Math.min(96, w * 2.3).toFixed(1)}%`,
          '--r': `${((r() - 0.5) * 14).toFixed(1)}deg`,
          zIndex: big ? 0 : 1,
        } as CSSProperties,
        shape: (i * 3 + seed) % 8,
        peel: i % 5 === 2,
      };
    });
  }, [seed, n]);
  return (
    <div className="rv-wall">
      {cells.map((c, i) => {
        const p = PICS[c.name];
        return (
          <span key={i} className="rv-wall-c" style={c.style}>
            <img
              className={`rv-wc-${c.shape}`}
              src={`${DIR}/${c.name}-${p.w[0]}.webp`}
              width={p.w[0]}
              height={Math.round((p.h * p.w[0]) / p.w[1])}
              alt=""
              loading={i < eager ? 'eager' : 'lazy'}
              decoding="async"
            />
            {c.peel && <span className="rv-wall-peel" />}
          </span>
        );
      })}
    </div>
  );
}

/** A set of loose pictures for a section, behind (and at the edges of) its words. */
function Collage({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={`rv-collage ${className ?? ''}`} aria-hidden="true">
      {children}
    </div>
  );
}

// ── hand-drawn strokes ───────────────────────────────────────────────────

/** A stroke through a list of points: each step a short wobbling run of straight steps. */
function scribble(pts: readonly Pt[], seed: number, amp = 0.5, step = 1.2): string {
  let d = '';
  for (let i = 1; i < pts.length; i++) {
    const [x1, y1] = pts[i - 1]!;
    const [x2, y2] = pts[i]!;
    d += wobbleLine({ seed: seed + i * 7, x1, y1, x2, y2, amp, step });
  }
  return d;
}

/** Points round an oval, as a polyline (the scribble makes it lumpy). */
function oval(cx: number, cy: number, rx: number, ry: number, n: number, a0 = 0, a1 = Math.PI * 2): Pt[] {
  return Array.from({ length: n + 1 }, (_, i) => {
    const a = a0 + ((a1 - a0) * i) / n;
    return [cx + Math.cos(a) * rx, cy + Math.sin(a) * ry] as const;
  });
}

type PictoKind = 'access' | 'coat' | 'lamp' | 'calendar';

function pictoStrokes(kind: PictoKind): Pt[][] {
  switch (kind) {
    case 'access':
      return [
        [
          [3, 20],
          [21, 20],
        ],
        [
          [5, 20],
          [5, 11],
          [12, 5],
          [19, 11],
          [19, 20],
        ],
        [
          [9, 20],
          [9, 14],
          [15, 14],
          [15, 20],
        ],
      ];
    case 'coat':
      return [
        [
          [9, 3],
          [4, 6],
          [5, 20],
          [10, 20],
          [10, 9],
        ],
        [
          [15, 3],
          [20, 6],
          [19, 20],
          [14, 20],
          [14, 9],
        ],
        oval(12, 3, 3, 2, 8, 0, Math.PI),
      ];
    case 'lamp':
      return [
        [
          [9, 18],
          [15, 18],
        ],
        [
          [10, 21],
          [14, 21],
        ],
        [...oval(12, 10, 6, 6, 12, Math.PI * 0.75, Math.PI * 2.25), [15, 14], [15, 18], [9, 18], [9, 14]],
      ];
    case 'calendar':
      return [
        [
          [4, 6],
          [20, 6],
          [20, 20],
          [4, 20],
          [4, 6],
        ],
        [
          [4, 11],
          [20, 11],
        ],
        [
          [8, 3],
          [8, 8],
        ],
        [
          [16, 3],
          [16, 8],
        ],
        [
          [8, 15],
          [11, 18],
        ],
        [
          [11, 15],
          [8, 18],
        ],
      ];
  }
}

/** A 24-unit pictogram, drawn by hand; aria-hidden, the panel carries the words. */
function Pictogram({ kind, seed }: { kind: PictoKind; seed: number }) {
  const strokes = useMemo(() => pictoStrokes(kind).map((s, i) => scribble(s, seed + i * 13, 0.35, 0.9)), [kind, seed]);
  return (
    <svg className="rv-pic" viewBox="0 0 24 24" fill="none" aria-hidden="true" focusable="false">
      <path className="rv-pic-blot" d={blobPath({ seed: seed + 5, cx: 12, cy: 12, r: 11, roughness: 0.24, spikes: 0.08 })} />
      {strokes.map((d, i) => (
        <path key={i} className="rv-pic-ink" d={d} />
      ))}
    </svg>
  );
}

// ── the oversized address ────────────────────────────────────────────────

/** The address, large, its letters filled with the 1755 map; below 520px it breaks as Verkstads-gatan. */
function BigAddress({ text }: { text: string }) {
  const m = /^(.*?)(gatan)(.*)$/i.exec(text);
  return (
    <h1 className="rv-address" dir="ltr">
      <span className="rv-sr">{text}</span>
      <span aria-hidden="true" className="rv-address-fill">
        {m ? (
          <>
            <span className="rv-a1">
              {m[1]}
              <span className="rv-hy">-</span>
            </span>
            <span className="rv-a2">
              {m[2]}
              {m[3]}
            </span>
          </>
        ) : (
          text
        )}
      </span>
    </h1>
  );
}

// ── the street plan ──────────────────────────────────────────────────────

/** The route from the side street to the door, as a wobbling polyline in plan units. */
const ROUTE: readonly Pt[] = [
  [671, 46],
  [667, 140],
  [673, 240],
  [668, 340],
  [664, 438],
  [612, 452],
  [540, 446],
  [470, 454],
  [416, 448],
  [409, 400],
  [414, 342],
];
const ROUTE_LEN = (() => {
  let s = 0;
  for (let i = 1; i < ROUTE.length; i++) s += Math.hypot(ROUTE[i]![0] - ROUTE[i - 1]![0], ROUTE[i]![1] - ROUTE[i - 1]![1]);
  return s;
})();
const CHEV_GAP = 34;
const CHEV_N = Math.floor(ROUTE_LEN / CHEV_GAP);

/** A chevron at distance `s` along the route: position and heading. */
function along(s: number): string {
  let left = s;
  for (let i = 1; i < ROUTE.length; i++) {
    const [ax, ay] = ROUTE[i - 1]!;
    const [bx, by] = ROUTE[i]!;
    const len = Math.hypot(bx - ax, by - ay);
    if (left <= len || i === ROUTE.length - 1) {
      const f = Math.min(1, left / len);
      const deg = (Math.atan2(by - ay, bx - ax) * 180) / Math.PI;
      return `translate(${(ax + (bx - ax) * f).toFixed(1)} ${(ay + (by - ay) * f).toFixed(1)}) rotate(${deg.toFixed(1)})`;
    }
    left -= len;
  }
  return '';
}

const chevronAt = (i: number, offset: number) => along((i * CHEV_GAP + offset) % (CHEV_N * CHEV_GAP));

/** Route units a second the chevrons march. */
const CHEV_SPEED = 26;

/** The route's corners: where each segment starts along the route, and its heading. */
const SEGMENTS = (() => {
  const out: { at: number; len: number; deg: number; a: Pt; b: Pt }[] = [];
  let at = 0;
  for (let i = 1; i < ROUTE.length; i++) {
    const a = ROUTE[i - 1]!;
    const b = ROUTE[i]!;
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    out.push({ at, len, deg: (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI, a, b });
    at += len;
  }
  return out;
})();

/**
 * Chevron `i`'s walk as keyframes: from its place to the next chevron's, turning sharply at any corner on the way, as
 * `along()` places it (CSS transforms on an SVG element are in its user units, origin 0 0).
 */
function chevronKeyframes(i: number): Keyframe[] {
  const from = i * CHEV_GAP;
  const to = from + CHEV_GAP;
  const at = (x: number, y: number, deg: number, offset: number): Keyframe => ({
    offset,
    transform: `translate(${x.toFixed(2)}px, ${y.toFixed(2)}px) rotate(${deg.toFixed(2)}deg)`,
  });
  const frames: Keyframe[] = [];
  const place = (s: number, offset: number) => {
    const seg = SEGMENTS.find((g, k) => s <= g.at + g.len || k === SEGMENTS.length - 1)!;
    const f = Math.min(1, (s - seg.at) / seg.len);
    frames.push(at(seg.a[0] + (seg.b[0] - seg.a[0]) * f, seg.a[1] + (seg.b[1] - seg.a[1]) * f, seg.deg, offset));
  };
  place(from, 0);
  for (let k = 1; k < SEGMENTS.length; k++) {
    const corner = SEGMENTS[k]!.at;
    if (corner <= from || corner >= to) continue;
    const off = (corner - from) / CHEV_GAP;
    const [x, y] = SEGMENTS[k]!.a;
    frames.push(at(x, y, SEGMENTS[k - 1]!.deg, off), at(x, y, SEGMENTS[k]!.deg, off));
  }
  place(to, 1);
  return frames;
}

function Street() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const ref = useRef<SVGGElement>(null);
  const tier = useMotionTier();
  // The chevrons march along the route on the compositor: one looping animation each, from its own place to the next
  // chevron's, which is the same walk the page's loop used to draw every frame. Lite and Still keep them where they
  // stand.
  useEffect(() => {
    const g = ref.current;
    if (tier !== 'full' || !g || typeof Element.prototype.animate !== 'function') return;
    const runs = [...g.querySelectorAll<SVGPathElement>('.rv-chev')].map((p, i) =>
      p.animate(chevronKeyframes(i), { duration: (CHEV_GAP / CHEV_SPEED) * 1000, iterations: Infinity, easing: 'linear' }),
    );
    return () => runs.forEach((a) => a.cancel());
  }, [tier]);
  const shapes = useMemo(
    () => ({
      road: ribbonPath({ seed: 41, x1: 20, y1: 450, x2: 790, y2: 450, w: 66, amp: 7 }),
      side: ribbonPath({ seed: 42, x1: 670, y1: 10, x2: 670, y2: 440, w: 62, amp: 6 }),
      roadLabel: wobbleLine({ seed: 43, x1: 100, y1: 476, x2: 640, y2: 476, amp: 5, step: 20 }),
      hall: tornRectPath({ seed: 44, w: 440, h: 210, tear: 5, perSide: 30 }),
      shop: tornRectPath({ seed: 45, w: 270, h: 68, tear: 4, perSide: 24 }),
      apron: tornRectPath({ seed: 46, w: 240, h: 90, tear: 4, perSide: 26 }),
      hatch: scribblePath({ seed: 47, x: 206, y: 336, w: 228, h: 78, loops: 14 }),
      door: wobbleLine({ seed: 48, x1: 392, y1: 331, x2: 432, y2: 331, amp: 1.2, step: 3 }),
      bays: [470, 500, 530, 560, 590].map((x, i) => wobbleLine({ seed: 50 + i, x1: x, y1: 342, x2: x, y2: 388, amp: 1.6, step: 3 })),
      here: starburstPath({ seed: 49, cx: 412, cy: 330, r: 24, rays: 12, inner: 0.5, jitter: 0.3 }),
      trail: scribble(ROUTE, 60, 2.2, 8),
      arrow: arrowPath({ seed: 61, x1: 500, y1: 176, x2: 426, y2: 314, w: 7, head: 3 }),
      river: ribbonPath({ seed: 62, x1: 20, y1: 26, x2: 620, y2: 22, w: 34, amp: 9 }),
    }),
    [],
  );
  return (
    <svg
      className="rv-street"
      viewBox="40 0 760 500"
      role="img"
      aria-label={t('visit.planAlt', {
        defaultValue:
          'Plan of the block: the foundry hall on Verkstadsgatan, the weighbridge apron and entrance on the street side, four parking spaces on the apron, the pattern shop at the north end.',
      })}
    >
      <path className="rv-river" d={shapes.river} />
      <path className="rv-road" d={shapes.road} />
      <path className="rv-road" d={shapes.side} />
      <path id="rv-road-label" className="rv-none" d={shapes.roadLabel} />
      <g transform="translate(120 120)">
        <path className="rv-block" d={shapes.hall} />
      </g>
      <g transform="translate(120 52)">
        <path className="rv-block rv-block-b" d={shapes.shop} />
      </g>
      <g transform="translate(200 330)">
        <path className="rv-hazard" d={shapes.apron} />
      </g>
      <path className="rv-hatch" d={shapes.hatch} />
      <path className="rv-door" d={shapes.door} />
      {shapes.bays.map((d, i) => (
        <path key={i} className="rv-bays" d={d} />
      ))}
      <path className="rv-trail" d={shapes.trail} />
      <g className="rv-lab">
        <text x="300" y="214" textAnchor="middle" className="rv-lab-l">
          {t('visit.planHall', { defaultValue: 'Foundry hall' })}
        </text>
        <text x="255" y="94" textAnchor="middle">
          {t('visit.planPatterns', { defaultValue: 'Pattern shop' })}
        </text>
        <text x="210" y="372" className="rv-lab-b">
          {t('visit.planBridge', { defaultValue: 'Weighbridge' })}
        </text>
        <text x="530" y="410" textAnchor="middle">
          P
        </text>
        <text className="rv-lab-road">
          <textPath href="#rv-road-label">{t('visit.planStreet', { defaultValue: 'Verkstadsgatan' })}</textPath>
        </text>
        <text x="712" y="210" textAnchor="middle" transform="rotate(-90 712 210)" className="rv-lab-road" dominantBaseline="middle">
          {t('visit.planCross', { defaultValue: 'side street' })}
        </text>
        <text x="556" y="160" textAnchor="end" className="rv-lab-here">
          {t('visit.max.here', { defaultValue: 'You are here' })}
        </text>
      </g>
      <path className="rv-arrow" d={shapes.arrow} />
      <g ref={ref} className="rv-march">
        {Array.from({ length: CHEV_N }, (_, i) => (
          <path key={i} className="rv-chev" d="M-8 -9L4 0L-8 9" transform={chevronAt(i, 0)} />
        ))}
      </g>
      <path className="rv-here" d={shapes.here} />
    </svg>
  );
}

// ── live values ──────────────────────────────────────────────────────────

/** The current instant: the render time on the server, the reader's clock on the client, ticking twice a minute. */
function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    setNow(new Date());
    const id = window.setInterval(() => setNow(new Date()), 30_000);
    return () => window.clearInterval(id);
  }, []);
  return now;
}

const SEASON_EVENT: Record<Season, SeasonEvent> = {
  spring: 'march-equinox',
  summer: 'june-solstice',
  autumn: 'september-equinox',
  winter: 'december-solstice',
};
const SEASONS: readonly Season[] = ['spring', 'summer', 'autumn', 'winter'];

/** The sunset on the coming equinox or solstice of each season (this year's if it is still ahead, else next year's). */
function seasonSunsets(now: Date): Record<Season, string> {
  const y = stockholmNow(now).y;
  const out = {} as Record<Season, string>;
  for (const s of SEASONS) {
    let r = seasonSunset(y, SEASON_EVENT[s]);
    const today = stockholmNow(now);
    if (Date.UTC(r.day.y, r.day.m - 1, r.day.d) < Date.UTC(today.y, today.m - 1, today.d)) r = seasonSunset(y + 1, SEASON_EVENT[s]);
    out[s] = r.sunset ? clockText(r.sunset.min) : '';
  }
  return out;
}

const MODE_SHAPE: Record<Mode, Shape> = { tram: 'burst', bus: 'blob', boat: 'tape' };

/**
 * Idle when unseen: marks each section `data-live` while it is on screen, and the CSS runs a section's motion at rest
 * only then. Server HTML has no mark, so it is the still composition.
 */
function useLiveSections(root: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = root.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) (e.target as HTMLElement).dataset.live = 'true';
          else delete (e.target as HTMLElement).dataset.live;
        }
      },
      { rootMargin: '80px' },
    );
    el.querySelectorAll('.rv-sec').forEach((s) => io.observe(s));
    return () => io.disconnect();
  }, [root]);
}

// ── the page ─────────────────────────────────────────────────────────────

export function VisitPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const lf = useLocaleFormat();
  const now = useNow();
  const status = useMemo(() => statusAt(now), [now]);
  const local = stockholmNow(now);
  const sunset = useMemo(() => sunsetTonight(now), [now]);
  const season = useMemo(() => seasonAt(now).season, [now]);
  const sunsets = useMemo(() => seasonSunsets(now), [now]);
  const cap = visitCaptions(t);
  const root = useRef<HTMLDivElement>(null);
  useLiveSections(root);

  const dayName = (d: Ymd) => lf.date(new Date(Date.UTC(d.y, d.m - 1, d.d, 12)), { weekday: 'long', timeZone: 'UTC' });
  const sign = signText(status, t, dayName);
  const lit = status.kind === 'doors' || status.kind === 'seating';
  const facts: [string, string, PaperKind, Shape][] = [
    [t('visit.taxi', { defaultValue: 'From Centralstationen' }), t('visit.taxiValue', { defaultValue: 'About 14 minutes by taxi' }), 'sun', 'tag'],
    [t('visit.parking', { defaultValue: 'Parking' }), t('visit.parkingValue', { defaultValue: 'Four spaces on the apron, first come' }), 'mint', 'ticket'],
    [t('visit.phone', { defaultValue: 'Telephone' }), '+46 31 18 14 63', 'pink', 'tape'],
  ];
  const addressLine = t('site.footer.street', { defaultValue: 'Verkstadsgatan 4, 417 07 Göteborg, Sverige' });
  const closing = t('visit.closingLine', { defaultValue: 'Doors at quarter past five. The bath is already cold.' });
  const ticker = STOPS.flatMap((s) => s.lines.map((l) => `${modeName(l.mode, t)} ${l.line} · ${s.name} · ${walkMinutes(s.at)}′`));

  return (
    <div className="rp-page rp-site rp-p-visit rv" ref={root}>
      {/* ── 1. the head: the address, the sign, the hours ─────────────────── */}
      <header className="rv-sec rv-head">
        <Collage>
          <Wall seed={1} eager={10} n={64} />
          <Loose name="boattrain" layer="mid" seed={4} at={[1, 3, 14, 70, 1, 30, -5]} shape="torn" motion="flap" eager />
          <Loose name="jamaica" layer="mid" seed={5} at={[84, 2, 15, 1, 30, 26, 6]} shape="tape" motion="peel" eager />
          <Loose name="poseidon" layer="mid" seed={6} at={[64, 60, 17, 68, 62, 32, -4]} shape="blob" motion="flap" eager />
          <Loose name="kungstradgarden" layer="mid" seed={7} at={[2, 70, 18, 0, 90, 40, 4]} shape="ticket" motion="peel" eager />
          <Loose name="packhus" layer="mid" seed={8} at={[82, 70, 17, 60, 92, 40, -7]} shape="torn" motion="flap" eager />
          <Loose name="ticket" layer="cut" seed={9} at={[90, 38, 8, 84, 40, 15, 14]} motion="bob" eager />
          <Loose name="gull" layer="cut" seed={10} at={[15, 46, 8, 2, 52, 18, -8]} motion="drift" eager />
        </Collage>
        <div className="rv-birds" aria-hidden="true">
          {(['swallowa', 'swallowb', 'swallowc', 'swallowd'] as const).map((n, i) => (
            <span key={n} className={`rv-bird rv-bird-${i}`}>
              <img src={`${DIR}/${n}-180.webp`} width={180} height={Math.round((PICS[n].h * 180) / 360)} alt="" decoding="async" />
            </span>
          ))}
        </div>

        <div className="rv-head-grid">
          <p className="rv-vert">
            <Paper kind="navy" shape="tape" seed={11} />
            <span>{t('visit.kicker', { defaultValue: 'Visit' })}</span>
          </p>
          <div className="rv-addr">
            <Paper kind="sun" shape="torn" seed={12} />
            <BigAddress text={t('visit.addressBig', { defaultValue: 'Verkstadsgatan 4' })} />
            <p className="rv-town" dir="auto">
              <Paper kind="pink" shape="tag" seed={13} />
              <span>{addressLine.replace(/^[^,]+,\s*/, '')}</span>
            </p>
          </div>
          <p className="rv-title" dir="auto">
            <span className="rv-ribbon" aria-hidden="true">
              <svg viewBox="0 0 400 60" preserveAspectRatio="none" focusable="false">
                <path d={ribbonPath({ seed: 14, x1: 4, y1: 30, x2: 396, y2: 30, w: 52, amp: 4 })} />
              </svg>
            </span>
            <span className="rv-title-t">{t('visit.title', { defaultValue: 'Verkstadsgatan 4. The door by the weighbridge.' })}</span>
          </p>
          <div className="rv-lede">
            <Paper kind="news" shape="torn" seed={15} />
            <span className="rv-lede-pic" aria-hidden="true" style={{ shapeOutside: polygonCss({ seed: 16, roughness: 0.18 }), clipPath: polygonCss({ seed: 16, roughness: 0.18 }) }}>
              <Img name="balloon" sizes="140px" eager />
            </span>
            <p dir="auto">
              {t('visit.lede', {
                defaultValue:
                  'A low brick hall with a corrugated roof and no sign larger than a dinner plate. If you can see a lorry scale set into the pavement, you are here.',
              })}
            </p>
          </div>

          <section className="rv-sign" aria-label={t('visit.signLabel', { defaultValue: 'Are we open' })}>
            <Paper kind="navy" shape="shield" seed={17} />
            <p className="rv-sign-k">
              <span className="rv-lamp" data-lit={lit ? 'true' : 'false'} aria-hidden="true" style={{ clipPath: starburstCss({ seed: 18, rays: 10, inner: 0.6, jitter: 0.25 }) }} />
              {t('visit.signKicker', { defaultValue: 'The sign' })}
            </p>
            <p className="rv-sign-main" role="status" dir="auto" suppressHydrationWarning>
              {sign.main}
            </p>
            <p className="rv-sign-sub" dir="auto" suppressHydrationWarning>
              {sign.sub}
            </p>
            <p className="rv-stamp" suppressHydrationWarning>
              {t('visit.max.clock', { defaultValue: 'Stockholm {{time}}', time: clockText(local.min) })}
            </p>
          </section>

          <section className="rv-hours" aria-labelledby="rv-hours-h">
            <Paper kind="mint" shape="tag" seed={19} />
            <h2 id="rv-hours-h" className="rv-k">
              {t('visit.doors', { defaultValue: 'Doors open' })}
            </h2>
            <p className="rv-hours-t" dir="ltr">
              <bdi>17:15</bdi>
              <span className="rv-sr"> / </span>
              <bdi>20:30</bdi>
            </p>
            <p className="rv-hours-s">{t('visit.doorsDays', { defaultValue: 'Wednesday to Saturday' })}</p>
          </section>
        </div>

        <div className="rv-ticker" aria-hidden="true">
          <Paper kind="navy" shape="tape" seed={20} />
          <div className="rv-ticker-run">
            {[0, 1].map((k) => (
              <span key={k}>
                {ticker.map((x, i) => (
                  <span key={i} className={`rv-tick rv-tick-${i % 4}`}>
                    {x}
                  </span>
                ))}
              </span>
            ))}
          </div>
        </div>
      </header>

      {/* ── 2. getting here: the street plan ──────────────────────────────── */}
      <section className="rv-sec rv-map" aria-labelledby="rv-map-h">
        <Collage>
          <Wall seed={2} n={84} />
          <Loose name="storacanal" layer="mid" seed={23} at={[1, 4, 17, 64, 1, 34, -6]} shape="blob" motion="flap" />
          <Loose name="lindholmen" layer="mid" seed={24} at={[83, 3, 16, 0, 22, 30, 5]} shape="ticket" motion="peel" />
          <Loose name="atlascard" layer="mid" seed={25} at={[2, 62, 15, 70, 60, 28, 7]} shape="tape" motion="flap" />
          <Loose name="murielcard" layer="mid" seed={26} at={[85, 60, 14, 0, 72, 28, -5]} shape="torn" motion="peel" />
          <Loose name="station" layer="mid" seed={27} at={[3, 34, 14, 66, 88, 34, 3]} shape="splat" />
          <Loose name="dividers" layer="cut" seed={28} at={[88, 36, 9, 82, 44, 16, -18]} motion="bob" />
          <Loose name="feldspar" layer="cut" seed={29} at={[12, 88, 7, 2, 96, 14, 9]} motion="drift" />
          <Loose name="fleuve" layer="cut" seed={30} at={[46, -3, 9, 40, -1, 20, -4]} motion="drift" />
        </Collage>
        <div className="rv-map-grid">
          <h2 id="rv-map-h" className="rv-h rv-h-map">
            <Paper kind="sun" shape="burst" seed={31} />
            <span>{t('visit.findTitle', { defaultValue: 'Getting here' })}</span>
          </h2>
          <div className="rv-map-fig">
            <Paper kind="cream" shape="torn" seed={32} />
            <Street />
          </div>
          <p className="rv-note rv-note-route" dir="auto">
            <Paper kind="pink" shape="torn" seed={33} />
            <span className="rv-note-arrow" aria-hidden="true">
              <svg viewBox="0 0 120 60" focusable="false">
                <path d={arrowPath({ seed: 34, x1: 112, y1: 50, x2: 10, y2: 12, w: 6, head: 3 })} />
              </svg>
            </span>
            <span>
              {t('visit.routeCaption', {
                defaultValue:
                  'Turn in from the side street, keep to the apron side of Verkstadsgatan, and the door is at the weighbridge. The block, not to scale; north is up.',
              })}
            </span>
          </p>
          <dl className="rv-facts">
            {facts.map(([k, v, paper, shape], i) => (
              <div key={k} className={`rv-fact rv-fact-${i}`}>
                <Paper kind={paper} shape={shape} seed={35 + i} />
                <dt>{k}</dt>
                <dd dir="auto">{v}</dd>
              </div>
            ))}
          </dl>
          <Poster name="timetable" seed={38} caption={cap.timetable} className="rv-pos-timetable" shape="ticket" paper="cream" capShape="tape" />
        </div>
      </section>

      {/* ── 3. tram, bus and ferry; parking; the toll ─────────────────────── */}
      <section className="rv-sec rv-ways" aria-labelledby="rv-ways-h">
        <Collage>
          <Wall seed={3} n={110} />
          <Loose name="greateastern" layer="mid" seed={43} at={[0, 2, 18, 62, 0, 36, -4]} shape="torn" motion="flap" />
          <Loose name="amsteamship" layer="mid" seed={44} at={[80, 1, 20, 0, 18, 40, 5]} shape="blob" motion="peel" />
          <Loose name="caleuro" layer="mid" seed={45} at={[84, 52, 15, 66, 46, 32, -6]} shape="tape" motion="flap" />
          <Loose name="racer" layer="mid" seed={46} at={[0, 74, 17, 0, 66, 36, 6]} shape="ticket" />
          <Loose name="floatingdock" layer="mid" seed={47} at={[82, 80, 16, 64, 86, 34, -3]} shape="splat" motion="peel" />
          <Loose name="seashell" layer="cut" seed={48} at={[17, -4, 7, 46, -2, 14, 12]} motion="bob" />
          <Loose name="duck" layer="cut" seed={49} at={[2, 44, 8, 84, 30, 15, -6]} motion="drift" />
        </Collage>
        <div className="rv-ways-grid">
          <h2 id="rv-ways-h" className="rv-h rv-h-ways">
            <Paper kind="mint" shape="splat" seed={51} />
            <span>{t('visit.max.waysTitle', { defaultValue: 'Tram, bus and ferry' })}</span>
          </h2>
          {STOPS.map((s, i) => {
            const m = metresFrom(s.at);
            const n = walkMinutes(s.at);
            return (
              <article key={s.id} className={`rv-stop rv-stop-${i}`} aria-labelledby={`rv-stop-${s.id}`}>
                <Paper kind={(['cream', 'sun', 'news'] as const)[i]!} shape="ticket" seed={52 + i} />
                <h3 id={`rv-stop-${s.id}`} className="rv-stop-name">
                  {s.name}
                </h3>
                <p className="rv-walk">
                  <span className="rv-num" dir="ltr">
                    {n}
                  </span>
                  <span className="rv-walk-l">{t('visit.max.minOnFoot', { defaultValue: 'min on foot' })}</span>
                </p>
                <p className="rv-metres">{t('visit.max.metres', { defaultValue: '{{m}} m from the door', m })}</p>
                <ul className="rv-lines">
                  {s.lines.map((l, j) => (
                    <li key={`${l.mode}${l.line}`} className={`rv-line rv-line-${l.mode}`}>
                      <span className="rv-line-bg" aria-hidden="true" style={{ clipPath: shapeCss(MODE_SHAPE[l.mode], 60 + i * 10 + j) }} />
                      <span className="rv-line-m">{modeName(l.mode, t)}</span> <span className="rv-line-n">{l.line}</span>
                    </li>
                  ))}
                </ul>
              </article>
            );
          })}
          <Poster name="calypso" seed={56} caption={cap.calypso} className="rv-pos-calypso" shape="blob" paper="mint" capShape="torn" />
          <p className="rv-note rv-note-check" dir="auto">
            <Paper kind="pink" shape="tape" seed={57} />
            <span>
              {t('visit.max.check', {
                defaultValue: 'Lines as of December 2026. They change at the timetable change, so check Västtrafik before you travel.',
              })}
            </span>
          </p>
          <section className="rv-park" aria-labelledby="rv-park-h">
            <Paper kind="cream" shape="torn" seed={58} />
            <h3 id="rv-park-h" className="rv-park-h">
              {t('visit.max.parkTitle', { defaultValue: 'Coming by car' })}
            </h3>
            <ul className="rv-park-l">
              <li>
                <span className="rv-num rv-num-s" dir="ltr">
                  P
                </span>
                {t('visit.parkingValue', { defaultValue: 'Four spaces on the apron, first come' })}
              </li>
              <li>
                <span className="rv-num rv-num-s" dir="ltr">
                  {walkMinutes(PARKING.skeppsbron)}′
                </span>
                {t('visit.max.parkSkeppsbron', {
                  defaultValue: 'Skeppsbron, a pay car park on the quay, {{m}} m away.',
                  m: metresFrom(PARKING.skeppsbron),
                })}
              </li>
              <li>
                <span className="rv-num rv-num-s" dir="ltr">
                  {walkMinutes(PARKING.rosenlund)}′
                </span>
                {t('visit.max.parkRosenlund', {
                  defaultValue: 'The multi-storey on Rosenlundsgatan, {{m}} m away.',
                  m: metresFrom(PARKING.rosenlund),
                })}
              </li>
            </ul>
          </section>
          <aside className="rv-toll" aria-labelledby="rv-toll-h">
            <Paper kind="sun" shape="burst" seed={59} />
            <h3 id="rv-toll-h" className="rv-toll-h">
              {t('visit.max.tollTitle', { defaultValue: 'Congestion tax' })}
            </h3>
            <p dir="auto">
              {t('visit.max.tollBody', {
                defaultValue: 'Weekdays until 18:29: 16 kr from 17:00, 9 kr from 18:00. None at weekends, on the day before a holiday, or in July.',
              })}
            </p>
          </aside>
          <Poster name="farewell" seed={70} caption={cap.farewell} className="rv-pos-farewell" shape="tape" paper="news" capShape="torn" />
        </div>
      </section>

      {/* ── 4. a short walk away ──────────────────────────────────────────── */}
      <section className="rv-sec rv-walks" aria-labelledby="rv-walks-h">
        <Collage>
          <Wall seed={4} n={100} />
          <Loose name="eddystone" layer="mid" seed={73} at={[0, 1, 11, 74, 0, 24, -5]} shape="tape" motion="flap" />
          <Loose name="collioure" layer="mid" seed={74} at={[86, 0, 14, 0, 30, 34, 6]} shape="blob" motion="peel" />
          <Loose name="prussia" layer="mid" seed={75} at={[90, 46, 10, 78, 58, 22, -4]} shape="torn" />
          <Loose name="herringnet" layer="mid" seed={76} at={[0, 78, 18, 0, 84, 40, 4]} shape="splat" motion="flap" />
          <Loose name="reckoning" layer="mid" seed={77} at={[80, 80, 18, 60, 92, 38, -6]} shape="ticket" motion="peel" />
          <Loose name="vulture" layer="cut" seed={78} at={[1, 40, 8, 2, 50, 16, 8]} motion="drift" />
          <Loose name="scarab" layer="cut" seed={79} at={[48, 94, 6, 44, 97, 12, -10]} motion="bob" />
        </Collage>
        <div className="rv-walks-grid">
          <h2 id="rv-walks-h" className="rv-h rv-h-walks">
            <Paper kind="pink" shape="torn" seed={81} />
            <span>{t('visit.max.walkTitle', { defaultValue: 'A short walk away' })}</span>
          </h2>
          {LANDMARKS.map((l, i) => {
            const { name, line } = landmarkText(l.id, t);
            const pic = (['brewer', 'fishfleet', 'janetudor', 'hinriksberg', 'corbiere', 'gustavadolf'] as const)[i]!;
            return (
              <article key={l.id} className={`rv-card rv-card-${i}`} aria-labelledby={`rv-lm-${l.id}`}>
                <span className="rv-card-pic" aria-hidden="true">
                  <Img name={pic} sizes="(max-width: 640px) 70vw, 22vw" mask={shapeCss((['torn', 'blob', 'ticket', 'tape', 'splat', 'torn'] as const)[i]!, 90 + i)} />
                </span>
                <div className="rv-card-t">
                  <Paper kind={(['news', 'mint', 'cream', 'sun', 'pink', 'news'] as const)[i]!} shape={(['tape', 'torn', 'tag', 'torn', 'ticket', 'tape'] as const)[i]!} seed={82 + i} />
                  <h3 id={`rv-lm-${l.id}`}>{name}</h3>
                  <p className="rv-card-d">
                    <span className="rv-num rv-num-s" dir="ltr">
                      {walkMinutes(l.at)}′
                    </span>
                    {t('visit.max.metresMin', { defaultValue: '{{m}} m, {{n}} min on foot', m: metresFrom(l.at), n: walkMinutes(l.at) })}
                  </p>
                  <p dir="auto">{line}</p>
                </div>
              </article>
            );
          })}
          <p className="rv-note rv-note-walk" dir="auto">
            <Paper kind="sun" shape="tape" seed={89} />
            <span className="rv-note-arrow" aria-hidden="true">
              <svg viewBox="0 0 120 60" focusable="false">
                <path d={arrowPath({ seed: 88, x1: 8, y1: 48, x2: 110, y2: 10, w: 6, head: 3 })} />
              </svg>
            </span>
            <span>{t('visit.max.walkNote', { defaultValue: 'Minutes are the straight line plus a third for corners, at 80 metres a minute.' })}</span>
          </p>
          <Poster name="packhus" seed={87} caption={cap.packhus} className="rv-pos-packhus" shape="splat" paper="cream" capShape="tag" />
        </div>
      </section>

      {/* ── 5. sunset tonight, and the year at the door ───────────────────── */}
      <section className="rv-sec rv-sun" aria-labelledby="rv-sun-h">
        <Collage>
          <Wall seed={5} n={100} />
          <Loose name="maisaka" layer="mid" seed={103} at={[0, 2, 17, 66, 0, 34, -5]} shape="torn" motion="flap" />
          <Loose name="mishima" layer="mid" seed={104} at={[83, 1, 17, 0, 24, 36, 6]} shape="ticket" motion="peel" />
          <Loose name="zodiaque" layer="mid" seed={105} at={[88, 44, 12, 76, 50, 24, -4]} shape="tape" />
          <Loose name="kiteboy" layer="mid" seed={106} at={[0, 84, 20, 0, 90, 44, 5]} shape="blob" motion="flap" />
          <Loose name="hydrangea" layer="mid" seed={107} at={[78, 82, 18, 58, 94, 40, -6]} shape="splat" motion="peel" />
          <Loose name="poppy" layer="cut" seed={108} at={[1, 40, 7, 84, 34, 14, 8]} motion="drift" />
          <Loose name="amethyst" layer="cut" seed={109} at={[44, -4, 7, 40, -2, 14, -12]} motion="bob" />
          <Loose name="shrike" layer="cut" seed={110} at={[92, 22, 7, 2, 60, 14, 6]} motion="drift" />
        </Collage>
        <div className="rv-sun-grid">
          <div className="rv-tonight">
            <Paper kind="navy" shape="burst" seed={111} />
            <h2 id="rv-sun-h" className="rv-tonight-h">
              {t('visit.max.sunTitle', { defaultValue: 'Sunset tonight' })}
            </h2>
            <p className="rv-sunset" dir="ltr" suppressHydrationWarning>
              {sunset ? clockText(sunset.min) : '—'}
            </p>
            {sunset && (
              <p className="rv-sun-l" suppressHydrationWarning>
                {sunset.beforeDoors >= 0
                  ? t('visit.max.sunBefore', { defaultValue: 'The sun is down {{n}} minutes before the first doors.', n: sunset.beforeDoors })
                  : t('visit.max.sunAfter', { defaultValue: 'The sun is still up {{n}} minutes after the first doors.', n: -sunset.beforeDoors })}
              </p>
            )}
          </div>
          <Poster name="mitsuke" seed={112} caption={cap.mitsuke} className="rv-pos-mitsuke" shape="torn" paper="sun" capShape="tape" />
          <Poster name="geese" seed={113} caption={cap.geese} className="rv-pos-geese" shape="ticket" paper="pink" capShape="torn" />
          <h2 className="rv-h rv-h-year">
            <Paper kind="pink" shape="tape" seed={114} />
            <span>{t('visit.max.yearTitle', { defaultValue: 'The year at the door' })}</span>
          </h2>
          {SEASONS.map((s, i) => (
            <article key={s} className={`rv-balloon rv-balloon-${i}`} data-now={s === season ? 'true' : 'false'} aria-labelledby={`rv-season-${s}`}>
              <Paper kind={(['mint', 'sun', 'pink', 'cream'] as const)[i]!} shape="blob" seed={115 + i} />
              <span className="rv-balloon-tail" aria-hidden="true" style={{ clipPath: jagged([[0, 0], [100, 10], [40, 100]], 120 + i, 4, 4) }} />
              <h3 id={`rv-season-${s}`} className="rv-balloon-h">
                {seasonName(s, t)}
                {s === season && (
                  <span className="rv-now" suppressHydrationWarning>
                    {t('visit.max.now', { defaultValue: 'Now' })}
                  </span>
                )}
              </h3>
              <p dir="auto">{seasonNote(s, t)}</p>
              <p className="rv-balloon-sun" suppressHydrationWarning>
                {seasonSunLine(s, sunsets[s], t)}
              </p>
            </article>
          ))}
          <Poster name="aurora" seed={124} caption={cap.aurora} className="rv-pos-aurora" shape="rag" paper="mint" capShape="tag" />
        </div>
      </section>

      {/* ── 6. the four questions guests ask first ────────────────────────── */}
      <section className="rv-sec rv-panels" aria-label={t('visit.max.panelsLabel', { defaultValue: 'Before you come' })}>
        <Collage>
          <Wall seed={6} n={84} />
          <Loose name="pipit" layer="cut" seed={133} at={[46, -4, 8, 44, -2, 16, -6]} motion="bob" />
          <Loose name="swallow" layer="cut" seed={134} at={[90, 46, 9, 82, 48, 16, 10]} motion="drift" />
        </Collage>
        <div className="rv-panels-grid">
          <section className="rv-p rv-p-access" aria-labelledby="rv-access">
            <Paper kind="cream" shape="torn" seed={135} />
            <Pictogram kind="access" seed={140} />
            <h2 id="rv-access" className="rv-ph">
              {t('visit.accessTitle', { defaultValue: 'Access' })}
            </h2>
            <p dir="auto">
              {t('visit.accessBody', {
                defaultValue:
                  'Step-free from the street across the weighbridge, a level concrete floor throughout, and an accessible toilet off the hall. Chairs without arms and a lower table can be set; say so when you book.',
              })}
            </p>
          </section>
          <Poster name="brewer" seed={141} caption={cap.brewer} className="rv-pos-brewer" shape="splat" paper="sun" capShape="tape" />
          <section className="rv-p rv-p-coat" aria-labelledby="rv-coat">
            <Paper kind="pink" shape="tag" seed={136} />
            <Pictogram kind="coat" seed={142} />
            <h2 id="rv-coat" className="rv-ph">
              {t('visit.dressTitle', { defaultValue: 'What to wear' })}
            </h2>
            <p dir="auto">
              {t('visit.dressBody', {
                defaultValue:
                  'Whatever you like. The hall is kept at nineteen degrees and the tables are steel, so bring a layer; coats are taken at the door.',
              })}
            </p>
          </section>
          <section className="rv-p rv-p-lamp" aria-labelledby="rv-lamp">
            <Paper kind="navy" shape="ticket" seed={137} />
            <Pictogram kind="lamp" seed={143} />
            <h2 id="rv-lamp" className="rv-ph">
              {t('visit.lightTitle', { defaultValue: 'The light' })}
            </h2>
            <p dir="auto">
              {t('visit.lightBody', {
                defaultValue:
                  'It is dark in here on purpose: nine per cent and a candle. If you need more light to read or to eat, ask for a lamp; we keep two, and nobody minds.',
              })}
            </p>
          </section>
          <Poster name="gull" seed={144} caption={cap.gull} className="rv-pos-gull" paper="mint" capShape="torn" />
          <section className="rv-p rv-p-cal" aria-labelledby="rv-cal">
            <Paper kind="mint" shape="tape" seed={138} />
            <Pictogram kind="calendar" seed={145} />
            <h2 id="rv-cal" className="rv-ph">
              {t('visit.closedTitle', { defaultValue: 'When we are closed' })}
            </h2>
            <p dir="auto">
              {t('visit.closedBody', {
                defaultValue:
                  'Sundays to Tuesdays (Tuesdays are for private dining), all of July, the week of midsummer, and from 22 December to 7 January.',
              })}
            </p>
            <p className="rv-stamp rv-stamp-cal" aria-hidden="true">
              {t('visit.max.shut', { defaultValue: 'Shut' })}
            </p>
          </section>
          <Poster name="hamngatorne" seed={146} caption={cap.hamngatorne} className="rv-pos-hamn" shape="blob" paper="news" capShape="ticket" />
        </div>
      </section>

      {/* ── 7. the closing line, as a ransom note, and the booking link ───── */}
      <footer className="rv-sec rv-close">
        <Collage>
          <Wall seed={7} n={56} />
          <Loose name="boattrain" layer="mid" seed={153} at={[2, 8, 13, 70, 2, 28, -6]} shape="blob" motion="flap" />
          <Loose name="corbiere" layer="mid" seed={154} at={[84, 10, 15, 0, 60, 34, 5]} shape="tape" motion="peel" />
          <Loose name="ticket" layer="cut" seed={155} at={[18, 60, 6, 84, 70, 13, -14]} motion="bob" />
        </Collage>
        <p className="rv-ransom" aria-label={closing}>
          {closing.split(/\s+/).map((w, i) => (
            <span key={i} className={`rv-rw rv-rw-${i % 6}`} aria-hidden="true">
              <Paper kind={(['sun', 'pink', 'navy', 'mint', 'cream', 'news'] as const)[i % 6]!} shape="rag" seed={160 + i} />
              <span>{w}</span>
            </span>
          ))}
        </p>
        <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid rv-btn">
          <span className="rv-btn-f" aria-hidden="true" />
          <span>{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
        </RrLink>
        <span className="rv-bolt" aria-hidden="true">
          <svg viewBox="0 0 200 60" focusable="false">
            <path d={boltPath({ seed: 170, x1: 4, y1: 30, x2: 196, y2: 30, w: 14, teeth: 6 })} />
          </svg>
        </span>
      </footer>
    </div>
  );
}
