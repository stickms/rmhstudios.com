/**
 * Private dining, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Private dining"
 * and "Second pass"): a banquet painting. Sixty-two pictures from thirteen worlds that have nothing to do with each
 * other: Dutch and Flemish feast canvases, Rococo tureen and salt-cellar engravings, chandeliers and candlesticks,
 * flower pieces and garlands, porcelain birds, drinking vessels and a nautilus cup, sea creatures in bronze, linen and
 * silk napkins, fireworks from Nuremberg, Paris and Edo, music in the inn, Göteborg stereographs of 1901 to 1906, a
 * Thorne miniature dining room, and NASA's candle in microgravity beside the Orion Nebula. Cherry, peacock blue,
 * saffron, rose and forest green fight lime, tangerine, turquoise, violet and magenta, in three layers: toned
 * background pictures, pictures beside the words, cut-outs across the seams. Text sits on napkin and linen scans.
 *
 * It keeps everything the plain page had: the table drawn from above that lays itself for the number chosen (the shop
 * table or the whole hall; its outline, chargers, dishes, glasses and candles lumpy and hand-drawn), the stepper, the
 * total, the deposit, the rule, the price a guest, the letterhead, the two rooms as the control, the four steps by
 * email and the mailto link built from the choice. It adds a menu card printed for the party's size, a note on how
 * the table is seated, what the deposit covers, a toast for the occasion, the Swedish table customs and two lines of
 * Göteborg history (sources: `sources/private.md`), and a caption on most pictures.
 *
 * Text, in many treatments: a ticker of the nine courses, the kicker along a wobbling path, the letterhead run
 * vertically, the lede broken into fragments of different faces, a typed index card taped down for the seating, a
 * price tag on a string, rubber stamps, a ransom-note heading, the toast in a speech balloon, Skål in picture-filled
 * letters, outlined giant numerals for the steps and the courses, the deposit flowing round a lobster, margin notes
 * with wobbly arrows.
 *
 * Motion. At rest, CSS: garlands sway, chandeliers swing, candle flames flicker, cut-outs drift and bob, the ticker
 * crawls. On scroll, CSS scroll-driven animations: the places land on the table as it comes into view, pictures ride
 * four parallax depths, the title's words tip apart as it leaves. One `useLiveLoop` boils the table outline (full tier
 * only), and a section a screen away pauses its motion. Server HTML is the still composition; under Still nothing moves and
 * nothing is hidden.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode, RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { DEPOSIT_SEK, DINING, HALL_TABLES, SHOP_TABLE, SVG_H, SVG_W, candlesFor, clampGuests, depositSek, placesFor, totalSek } from '@/lib/rebar-rutabaga/dining';
import type { DiningMode } from '@/lib/rebar-rutabaga/dining';
import { OCCASIONS, depositShare, menuCard, seatingPlan, type Occasion } from '@/lib/rebar-rutabaga/private-table';
import { arrowPath, blobPath, rng, jitterPolygonCss, polygonCss, ribbonPath, scribblePath, splatCss, starburstCss, starburstPath, tapeCss, tornRectPath, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { courseText } from './copy';
import { depositLines, houseToast, privateCaptions, tableCustoms, type PrivatePic } from './private-copy';
import { useKronor } from './shared';
import { useLiveLoop, useMotionTier } from './motion/useLiveLoop';
import { useBoilItem, useBoilWorker } from './motion/useBoil';
import type { BoilSpec } from './motion/boil-geometry';

const MAIL = 'bord@rebarochrutabaga.se';
const MAX_PLACES = 22;
const MAX_CANDLES = 6;
/** The shop table fills its plate: the viewBox is cut to the table, its places and the ruler, so the label is legible. */
const SHOP_VIEW = '30 100 660 236';

// ── shapes ───────────────────────────────────────────────────────────────


/** A field's torn outline on paper, for a decorative child: links and focus rings beside it are never clipped. */
function Field({ seed, tear = 2.4, paper = 'napkin', className }: { seed: number; tear?: number; paper?: 'napkin' | 'senses'; className?: string }) {
  return <span aria-hidden="true" className={`rpd-field rpd-paper-${paper} ${className ?? ''}`} style={{ clipPath: jitterPolygonCss({ seed, tear, perSide: 20 }) }} />;
}

/** A strip of torn tape. */
function Tape({ seed, className }: { seed: number; className: string }) {
  return <span aria-hidden="true" className={`rpd-tape ${className}`} style={{ clipPath: tapeCss({ seed }) }} />;
}

/** A splat or a starburst of colour behind something. */
function Splash({ seed, kind, className }: { seed: number; kind: 'splat' | 'star'; className: string }) {
  const clip = kind === 'splat' ? splatCss({ seed, fingers: 7 + (seed % 4) }) : starburstCss({ seed, rays: 13 + (seed % 7), inner: 0.6, jitter: 0.3 });
  return <span aria-hidden="true" className={`rpd-splash ${className}`} style={{ clipPath: clip }} />;
}

// ── pictures ─────────────────────────────────────────────────────────────

const DIR = '/rebar-rutabaga/collage/private';
/** Each picture: its two output widths, the height of the larger, and whether it already floats free (alpha). */
const PICS: Record<PrivatePic, { w: readonly [number, number]; h: number; cut: boolean }> = {
  auguste: { w: [350, 700], h: 487, cut: true },
  bnapkin: { w: [400, 800], h: 948, cut: false },
  bosschaert: { w: [250, 500], h: 726, cut: false },
  coin: { w: [180, 360], h: 152, cut: true },
  boulton: { w: [180, 360], h: 284, cut: true },
  boyvin: { w: [230, 460], h: 682, cut: true },
  brass: { w: [300, 600], h: 680, cut: true },
  candlesticks: { w: [260, 520], h: 414, cut: true },
  centerpiece: { w: [180, 360], h: 344, cut: true },
  crayfish: { w: [180, 360], h: 240, cut: true },
  deheem: { w: [410, 820], h: 536, cut: false },
  dice: { w: [180, 360], h: 497, cut: true },
  dietzsch: { w: [250, 500], h: 683, cut: false },
  diningroom: { w: [600, 1200], h: 738, cut: false },
  dusart: { w: [250, 500], h: 538, cut: true },
  eagle: { w: [400, 800], h: 431, cut: false },
  export: { w: [180, 360], h: 235, cut: true },
  festoon: { w: [150, 300], h: 761, cut: true },
  fireworks: { w: [400, 800], h: 287, cut: true },
  fishmarket: { w: [240, 480], h: 429, cut: false },
  flame: { w: [280, 560], h: 354, cut: false },
  flegel: { w: [300, 600], h: 442, cut: false },
  garthwaite: { w: [215, 430], h: 727, cut: false },
  goblet: { w: [180, 360], h: 490, cut: false },
  grapes: { w: [120, 240], h: 512, cut: false },
  gumley: { w: [300, 600], h: 685, cut: true },
  hals: { w: [450, 900], h: 566, cut: false },
  harbour: { w: [240, 480], h: 442, cut: false },
  hiroshige: { w: [300, 600], h: 599, cut: false },
  horn: { w: [280, 560], h: 244, cut: true },
  key: { w: [120, 240], h: 366, cut: true },
  ladle: { w: [150, 300], h: 303, cut: true },
  hurdygurdy: { w: [250, 500], h: 578, cut: false },
  linen: { w: [400, 800], h: 1083, cut: false },
  lobster: { w: [300, 600], h: 390, cut: true },
  luster: { w: [180, 360], h: 544, cut: true },
  lute: { w: [190, 380], h: 506, cut: true },
  market: { w: [240, 480], h: 420, cut: false },
  meissonnier: { w: [350, 700], h: 684, cut: true },
  moillon: { w: [300, 600], h: 448, cut: false },
  moreau: { w: [350, 700], h: 417, cut: false },
  napkin: { w: [450, 900], h: 997, cut: false },
  nautilus: { w: [180, 360], h: 470, cut: true },
  orion: { w: [500, 1000], h: 833, cut: false },
  orionflame: { w: [300, 600], h: 588, cut: false },
  oudry: { w: [300, 600], h: 582, cut: false },
  parrot: { w: [180, 360], h: 518, cut: true },
  partridge: { w: [180, 360], h: 317, cut: true },
  peacock: { w: [260, 520], h: 581, cut: true },
  peeters: { w: [250, 500], h: 608, cut: false },
  pheasant: { w: [250, 500], h: 719, cut: false },
  pineapple: { w: [150, 300], h: 688, cut: true },
  punch: { w: [180, 360], h: 200, cut: false },
  purse: { w: [150, 300], h: 398, cut: true },
  rose: { w: [230, 460], h: 637, cut: true },
  salt: { w: [180, 360], h: 268, cut: true },
  schongauer: { w: [300, 600], h: 402, cut: true },
  senses: { w: [450, 900], h: 812, cut: false },
  shell: { w: [250, 500], h: 342, cut: true },
  siren: { w: [180, 360], h: 469, cut: true },
  snyders: { w: [600, 1200], h: 785, cut: false },
  square: { w: [240, 480], h: 429, cut: false },
  strada: { w: [210, 420], h: 682, cut: true },
  toast: { w: [240, 480], h: 430, cut: false },
  tulips: { w: [260, 520], h: 708, cut: true },
  tulipvase: { w: [180, 360], h: 452, cut: true },
  verdure: { w: [150, 300], h: 856, cut: false },
};

/**
 * The shelf's cut-out step keeps the source background at the small width for these three (their small files come out
 * with a dark box round the object), so they are served at their large width only, a few kilobytes each.
 */
const LARGE_ONLY: ReadonlySet<PrivatePic> = new Set(['dice', 'partridge', 'purse']);

type Motion = 'drift' | 'bob' | 'sway' | 'swing' | 'hang' | 'spin' | 'crawl' | 'still';

/**
 * Where a picture sits in its section: `x`, `y` in per cent of the section, `w` in vw (desktop), and the same on a
 * phone (`mx`, `my`, `mw`, 800 px and under). `r` is its resting tilt, `d` its parallax depth.
 */
interface Spot {
  n: PrivatePic;
  x: number;
  y: number;
  w: number;
  mx: number;
  my: number;
  mw: number;
  r?: number;
  d?: 1 | 2 | 3 | 4;
  m?: Motion;
  cap?: boolean;
  eager?: boolean;
}

function Img({ name, seed, eager, sizes }: { name: PrivatePic; seed: number; eager?: boolean; sizes: string }) {
  const p = PICS[name];
  const mask = p.cut ? undefined : polygonCss({ seed, roughness: 0.26, spikes: 0.07 });
  const large = LARGE_ONLY.has(name);
  return (
    <img
      src={`${DIR}/${name}-${p.w[large ? 1 : 0]}.webp`}
      srcSet={large ? undefined : `${DIR}/${name}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${name}-${p.w[1]}.webp ${p.w[1]}w`}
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

/** A layer of pictures, each placed by its spot; captioned ones carry their record on a torn tag. */
function Layer({ spots, seed, className, captions }: { spots: readonly Spot[]; seed: number; className: string; captions: Partial<Record<PrivatePic, string>> }) {
  return (
    <div className={`rpd-layer ${className}`}>
      {spots.map((s, i) => {
        const caption = s.cap ? captions[s.n] : undefined;
        const style = { '--x': `${s.x}%`, '--y': `${s.y}%`, '--w': s.w, '--mx': `${s.mx}%`, '--my': `${s.my}%`, '--mw': s.mw, '--r': `${s.r ?? 0}deg`, '--k': i, '--cs': s.x > 60 ? 1 : 0, '--mcs': s.mx > 55 ? 1 : 0 } as CSSProperties;
        const cls = `rpd-pic rpd-depth-${s.d ?? 1} rpd-m-${s.m ?? 'still'}`;
        const sizes = `(max-width: 800px) ${s.mw}vw, ${s.w}vw`;
        if (caption) {
          return (
            <figure key={s.n} className={cls} style={style} data-pic={s.n}>
              <span className="rpd-pic-move" aria-hidden="true">
                <Img name={s.n} seed={seed + i * 7} eager={s.eager} sizes={sizes} />
              </span>
              <figcaption className="rpd-cap">
                <Field seed={seed + i * 7 + 900} tear={2.6} paper={i % 2 ? 'senses' : 'napkin'} />
                <span>{caption}</span>
              </figcaption>
            </figure>
          );
        }
        return (
          <span key={s.n} className={cls} style={style} data-pic={s.n} aria-hidden="true">
            <span className="rpd-pic-move">
              <Img name={s.n} seed={seed + i * 7} eager={s.eager} sizes={sizes} />
            </span>
          </span>
        );
      })}
    </div>
  );
}

/** Outlines for the ground pieces, written once on the page root: torn sheets with deep bites (even) and broad lumps
 * (odd). Each ground names three, a different trio per section. */
const GROUND_SHAPES = 6;
const GROUND_VARS = (() => {
  const out: Record<string, string> = {};
  for (let i = 0; i < GROUND_SHAPES; i++)
    out[`--pg${i}`] = i % 2 === 0 ? jitterPolygonCss({ seed: 6100 + i * 13, tear: 3.6 + i * 0.7, perSide: 15 }) : polygonCss({ seed: 6100 + i * 13, roughness: 0.15, spikes: 0.05 });
  return out as CSSProperties;
})();

/** Where a ground's three pieces lie (per cent of the ground's frame), how each leans and which part of the picture
 * shows: a large torn sheet hanging off one side at the top, a lump of the picture flipped lower down on that side, and
 * a sheet hanging off the other side at the foot. Drawn from the section's seed, so no two sections repeat. */
function groundPieces(seed: number) {
  const r = rng(seed);
  const lean = () => {
    const a = 3 + r() * 3;
    return Math.round((r() < 0.5 ? -a : a) * 10) / 10;
  };
  const side = r() < 0.5;
  const w0 = 92 + r() * 30;
  const w1 = 66 + r() * 26;
  const w2 = 74 + r() * 30;
  const h0 = 66 + r() * 14;
  const h1 = 50 + r() * 14;
  const h2 = 58 + r() * 14;
  const k = seed % (GROUND_SHAPES / 2);
  const f = (n: number) => Math.round(n * 10) / 10;
  return [
    { x: f(side ? -4 - r() * 16 : 100 - w0 + 4 + r() * 16), y: f(-12 + r() * 4), w: f(w0), h: f(h0), rot: lean(), shape: 2 * k, pos: `${Math.round(r() * 100)}% ${Math.round(70 + r() * 30)}%`, flip: false },
    { x: f(side ? -12 + r() * 14 : 100 - w1 - 2 + r() * 14), y: f(38 + r() * 12), w: f(w1), h: f(h1), rot: lean(), shape: 2 * k + 1, pos: `${Math.round(r() * 100)}% ${Math.round(r() * 100)}%`, flip: true },
    { x: f(side ? 100 - w2 + 4 + r() * 16 : -4 - r() * 16), y: f(100 - h2 + 1 + r() * 7), w: f(w2), h: f(h2), rot: lean(), shape: (2 * k + 2) % GROUND_SHAPES, pos: `${Math.round(r() * 100)}% ${Math.round(r() * 100)}%`, flip: r() < 0.4 },
  ];
}

/** A section's ground: three overlapping torn pieces of one large toned picture (one file, so no extra bytes), each a
 * different size, lean and outline, over the section's colour and a textured scan. Never one full-bleed rectangle. */
function Ground({ name, seed, eager }: { name: PrivatePic; seed: number; eager?: boolean }) {
  const p = PICS[name];
  return (
    <span className={`rpd-ground rpd-ground-${name}`} aria-hidden="true">
      <span className="rpd-gframe">
        {groundPieces(seed).map((g, j) => (
          <img
            key={j}
            className={`rpd-gpiece${g.flip ? ' rpd-gpiece-flip' : ''}`}
            style={
              {
                insetInlineStart: `${g.x}%`,
                insetBlockStart: `${g.y}%`,
                inlineSize: `${g.w}%`,
                blockSize: `${g.h}%`,
                objectPosition: g.pos,
                rotate: `${g.rot}deg`,
                clipPath: `var(--pg${g.shape})`,
              } as CSSProperties
            }
            src={`${DIR}/${name}-${p.w[0]}.webp`}
            srcSet={`${DIR}/${name}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${name}-${p.w[1]}.webp ${p.w[1]}w`}
            sizes="100vw"
            width={p.w[1]}
            height={p.h}
            alt=""
            loading={eager ? 'eager' : 'lazy'}
            decoding="async"
          />
        ))}
      </span>
    </span>
  );
}

/** A strip of small cut-outs down a slip's edge, in a margin the words never enter (a long slip on a phone needs them). */
function Margin({ names, seed, className }: { names: readonly PrivatePic[]; seed: number; className: string }) {
  return (
    <span className={`rpd-margin ${className}`} aria-hidden="true">
      {names.map((n, i) => (
        <span key={n} className={`rpd-margin-pic rpd-margin-${i}`}>
          <Img name={n} seed={seed + i * 5} sizes="(max-width: 800px) 72px, 96px" />
        </span>
      ))}
    </span>
  );
}

// ── the boiling colour blobs over each ground ────────────────────────────

type Fill = 'cherry' | 'peacock' | 'saffron' | 'rose' | 'forest' | 'wine' | 'lime' | 'tangerine' | 'turquoise' | 'violet' | 'magenta';
interface SlabSpec {
  seed: number;
  cx: number;
  cy: number;
  r: number;
  aspect: number;
  fill: Fill;
}

/**
 * Translucent blobs of clashing colour over a section's ground picture. They hold still: a boil here would repaint a
 * blended layer the size of the section a dozen times a second, which costs more than it gives.
 */
function Slabs({ slabs }: { slabs: readonly SlabSpec[] }) {
  return (
    <span className="rpd-slabs-wrap" aria-hidden="true">
      <svg className="rpd-slabs" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
        {slabs.map((s) => (
          <path key={s.seed} className={`rpd-slab rpd-f-${s.fill}`} d={blobPath({ seed: s.seed, cx: s.cx, cy: s.cy, r: s.r, aspect: s.aspect, roughness: 0.3, spikes: 0.04, points: 110 })} />
        ))}
      </svg>
    </span>
  );
}

// ── a garland across each seam, with words strung along it ──────────────

const GARLAND_FILLS: readonly Fill[] = ['forest', 'rose', 'saffron', 'cherry', 'lime', 'peacock', 'magenta', 'forest', 'tangerine', 'turquoise', 'violet'];

/** A festoon hung across a seam: a wobbling cord with leaves and blooms of every size; CSS sways it. */
function Garland({ seed, className }: { seed: number; className?: string }) {
  const { cord, buds } = useMemo(() => {
    const pts: [number, number][] = [];
    for (let i = 0; i <= 24; i++) pts.push([(i / 24) * 1000, 18 + Math.abs(Math.sin((i / 24) * Math.PI * 2)) * 62]);
    let d = '';
    for (let i = 1; i < pts.length; i++) d += wobbleLine({ seed: seed + i, x1: pts[i - 1]![0], y1: pts[i - 1]![1], x2: pts[i]![0], y2: pts[i]![1], amp: 2.5, step: 6 });
    const b = pts.slice(1, -1).map(([x, y], i) => {
      const r = 9 + ((seed * 7 + i * 13) % 11);
      const star = (i + seed) % 5 === 0;
      return {
        d: star
          ? starburstPath({ seed: seed * 31 + i, cx: x, cy: y + 4, r: r * 1.3, rays: 9 + (i % 5), inner: 0.5 })
          : blobPath({ seed: seed * 31 + i, cx: x + ((i * 17) % 9) - 4, cy: y + 4 + ((i * 11) % 7), r, aspect: 1 + ((i * 5) % 4) * 0.18, roughness: 0.34, spikes: 0.12 }),
        fill: GARLAND_FILLS[(i + seed) % GARLAND_FILLS.length]!,
      };
    });
    return { cord: d, buds: b };
  }, [seed]);
  return (
    // The sway rides on the box and the walk (useRestless) on the svg inside it: two transform animations on one
    // element are not run on the compositor, and neither is a sway on a group inside the svg, whose strokes keep their
    // width (`non-scaling-stroke`). Measured: either way ticked the main thread about nine times a second.
    <span className={`rpd-garland rpd-garland-sway ${className ?? ''}`} aria-hidden="true">
      <svg className="rpd-garland-svg" viewBox="0 0 1000 110" preserveAspectRatio="none" focusable="false">
        <path className="rpd-cord" d={cord} />
        {buds.map((b, i) => (
          <path key={i} className={`rpd-bud rpd-f-${b.fill}`} d={b.d} />
        ))}
      </svg>
    </span>
  );
}

/** Words set along a wobbling path (SVG textPath): selectable, read in order. */
function PathWords({ seed, children, className, id }: { seed: number; children: ReactNode; className: string; id: string }) {
  const d = useMemo(() => {
    let s = '';
    const pts = Array.from({ length: 9 }, (_, i) => [10 + i * 72.5, 52 + Math.sin(i * 1.3 + seed) * 16] as const);
    for (let i = 1; i < pts.length; i++) s += wobbleLine({ seed: seed + i, x1: pts[i - 1]![0], y1: pts[i - 1]![1], x2: pts[i]![0], y2: pts[i]![1], amp: 2, step: 6 }).replace(i > 1 ? /^M[^L]*/ : /$^/, '');
    return s;
  }, [seed]);
  return (
    <svg className={className} viewBox="0 0 600 90" focusable="false">
      <path id={id} d={d} className="rpd-pathline" />
      <text>
        <textPath href={`#${id}`} startOffset="2%">
          {children}
        </textPath>
      </text>
    </svg>
  );
}

/** A hand-drawn arrow pointing from a margin note at what it is about. */
function Arrow({ seed, flip, className }: { seed: number; flip?: boolean; className: string }) {
  const d = useMemo(() => arrowPath({ seed, x1: flip ? 110 : 10, y1: 12, x2: flip ? 14 : 106, y2: 52, w: 4.5, head: 3 }), [seed, flip]);
  return (
    <svg className={`rpd-arrow ${className}`} viewBox="0 0 120 64" aria-hidden="true" focusable="false">
      <path d={d} />
    </svg>
  );
}

// ── the table seen from above ────────────────────────────────────────────

/** One place setting, drawn once per index: a lumpy charger, a lumpy dish, a wobbling glass and two bent pieces of cutlery. */
const PLACE_ART = Array.from({ length: MAX_PLACES }, (_, i) => ({
  charger: blobPath({ seed: 3000 + i * 7, cx: 0, cy: 0, r: 17.7, roughness: 0.24, spikes: 0.08, points: 96 }),
  dish: blobPath({ seed: 3500 + i * 11, cx: 0, cy: 0, r: 11.5, roughness: 0.3, spikes: 0.06, points: 96, aspect: 1.08 }),
  glassN: blobPath({ seed: 4000 + i * 5, cx: 38, cy: -3, r: 5.5, roughness: 0.32, spikes: 0.12, points: 96 }),
  glassS: blobPath({ seed: 4000 + i * 5, cx: 38, cy: 3, r: 5.5, roughness: 0.32, spikes: 0.12, points: 96 }),
  cutlery:
    wobbleLine({ seed: 4500 + i, x1: -28, y1: -15, x2: -28, y2: 15, amp: 1.6, step: 2 }) + wobbleLine({ seed: 4600 + i, x1: 28, y1: -17, x2: 28, y2: 17, amp: 1.6, step: 2 }),
}));
const CANDLE_ART = Array.from({ length: MAX_CANDLES }, (_, j) => ({
  halo: blobPath({ seed: 5000 + j * 3, cx: 0, cy: -2, r: 13, roughness: 0.34, spikes: 0.1, points: 96 }),
  flame: blobPath({ seed: 5100 + j * 3, cx: 0, cy: -2, r: 6, aspect: 0.6, roughness: 0.3, spikes: 0.08, points: 96 }),
  wick: wobbleLine({ seed: 5200 + j, x1: 0, y1: 4, x2: 0, y2: -1, amp: 0.6, step: 1 }),
}));
const shopTable = (t: number) => tornRectPath({ seed: 6001, w: SHOP_TABLE.w, h: SHOP_TABLE.h, tear: 7, perSide: 70, t });
const hallTable = (i: number, t: number) => tornRectPath({ seed: 6100 + i * 13, w: HALL_TABLES[i]!.w, h: HALL_TABLES[i]!.h, tear: 4.5, perSide: 42, t });
const RUNNER = ribbonPath({ seed: 6200, x1: SHOP_TABLE.x + 18, y1: SHOP_TABLE.y + SHOP_TABLE.h / 2, x2: SHOP_TABLE.x + SHOP_TABLE.w - 18, y2: SHOP_TABLE.y + SHOP_TABLE.h / 2, w: 26, amp: 5 });
const FLOOR = blobPath({ seed: 6400, cx: SVG_W / 2, cy: SVG_H / 2, r: 178, aspect: 2.15, roughness: 0.12, spikes: 0.04, points: 220 });
const RULER =
  wobbleLine({ seed: 6300, x1: SHOP_TABLE.x, y1: SHOP_TABLE.y + SHOP_TABLE.h + 34, x2: SHOP_TABLE.x + SHOP_TABLE.w, y2: SHOP_TABLE.y + SHOP_TABLE.h + 34, amp: 2.4, step: 8 }) +
  wobbleLine({ seed: 6301, x1: SHOP_TABLE.x, y1: SHOP_TABLE.y + SHOP_TABLE.h + 26, x2: SHOP_TABLE.x, y2: SHOP_TABLE.y + SHOP_TABLE.h + 42, amp: 1, step: 2 }) +
  wobbleLine({ seed: 6302, x1: SHOP_TABLE.x + SHOP_TABLE.w, y1: SHOP_TABLE.y + SHOP_TABLE.h + 26, x2: SHOP_TABLE.x + SHOP_TABLE.w, y2: SHOP_TABLE.y + SHOP_TABLE.h + 42, amp: 1, step: 2 });

const TOP_SPEED = 0.04;

/**
 * What the boil worker draws under the tablescape: the floor, the tops of the tables on show (boiling as the loop below
 * boils them) and, at the shop table, the runner. Colours come from the SVG's own computed style.
 */
function scapeSpec(svg: SVGSVGElement, mode: DiningMode): BoilSpec | null {
  const vb = svg.viewBox.baseVal;
  const floor = svg.querySelector('.rpd-floor');
  const top = svg.querySelector('.rpd-top');
  const runner = svg.querySelector('.rpd-runner');
  if (!vb || !vb.width || !floor || !top || !runner) return null;
  const fs = getComputedStyle(floor);
  const ts = getComputedStyle(top);
  const rs = getComputedStyle(runner);
  const shop = mode === 'patterns';
  return {
    shape: {
      kind: 'tables',
      speed: TOP_SPEED,
      tables: shop
        ? [{ seed: 6001, x: SHOP_TABLE.x, y: SHOP_TABLE.y, w: SHOP_TABLE.w, h: SHOP_TABLE.h, tear: 7, perSide: 70, phase: 0 }]
        : HALL_TABLES.map((tb, i) => ({ seed: 6100 + i * 13, x: tb.x, y: tb.y, w: tb.w, h: tb.h, tear: 4.5, perSide: 42, phase: i + 1 })),
    },
    view: [vb.width, vb.height],
    origin: [vb.x, vb.y],
    margin: 0,
    fill: ts.fill,
    fps: 12,
    stroke: { color: ts.stroke, px: parseFloat(ts.strokeWidth) || 0, user: true },
    under: [{ d: FLOOR, fill: fs.fill, alpha: Number(fs.opacity) }],
    extras: shop ? [{ d: RUNNER, fill: rs.fill, alpha: Number(rs.opacity) }] : [],
  };
}

function Tablescape({ mode, guests }: { mode: DiningMode; guests: number }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const places = placesFor(mode, guests);
  const candles = candlesFor(mode, guests);
  const scale = mode === 'patterns' ? 1.15 : 0.62;
  const ref = useRef<SVGSVGElement>(null);
  const full = useRef(false);
  const acc = useRef(0);
  const shown = useRef(mode);
  shown.current = mode;
  // Full tier, where the browser can draw off the main thread: the boil worker draws the floor, the tops and the runner
  // on a canvas under the SVG, and the main thread does nothing at rest. Elsewhere the loop below boils the tops.
  const boil = useBoilWorker(useMotionTier());
  const box = useRef<HTMLSpanElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const handle = useBoilItem(boil, box, canvas, ref, (svg) => scapeSpec(svg, shown.current));
  useEffect(() => {
    handle.current?.respec();
  }, [mode, handle]);
  const unlooped = useRef<SVGSVGElement>(null);
  // Full tier: the table tops boil slowly, as if painted wet. One path write per table, twelve times a second.
  const tier = useLiveLoop(
    boil ? unlooped : ref,
    (sec, dt) => {
      if (!full.current) return;
      acc.current += dt;
      if (acc.current < 0.75 / 12) return;
      acc.current = 0;
      // only the tables on show: the other mode's are hidden, and a path written there is work nobody sees
      const tops = ref.current?.querySelectorAll<SVGPathElement>('.rpd-top');
      tops?.forEach((p, i) => {
        if ((i === 0) === (shown.current === 'patterns')) p.setAttribute('d', i === 0 ? shopTable(sec * TOP_SPEED) : hallTable(i - 1, sec * TOP_SPEED + i));
      });
    },
    {
      onStill: () => {
        const tops = ref.current?.querySelectorAll<SVGPathElement>('.rpd-top');
        tops?.forEach((p, i) => p.setAttribute('d', i === 0 ? shopTable(0) : hallTable(i - 1, 0)));
      },
      fps: 12,
    },
  );
  full.current = tier === 'full';
  return (
    <div className="rpd-scape-stack">
      {/* rr-skip: the page's walk leaves the SVG be (it holds words), so it leaves the canvas under it be too */}
      {boil && (
        <span ref={box} className="rr-boil rr-boil-fill rpd-scape-boil rr-skip" aria-hidden="true">
          <canvas ref={canvas} />
        </span>
      )}
      <svg
        ref={ref}
        className="rp-scape rr-boil-host"
        viewBox={mode === 'patterns' ? SHOP_VIEW : `0 0 ${SVG_W} ${SVG_H}`}
        data-mode={mode}
        role="img"
        aria-label={
          mode === 'patterns'
            ? t('private.scapeLabelShop', { defaultValue: 'The pattern shop seen from above: one steel table, {{n}} places and {{c}} candles.', n: guests, c: candles.length })
            : t('private.scapeLabelHall', { defaultValue: 'The hall seen from above: six steel tables, {{n}} places and six candles.', n: guests })
        }
      >
        <path className="rpd-floor" d={FLOOR} />
        <g className="rp-tables" data-on={mode === 'patterns' ? 'true' : 'false'}>
          <path className="rpd-top" transform={`translate(${SHOP_TABLE.x} ${SHOP_TABLE.y})`} d={shopTable(0)} />
          <path className="rpd-runner" d={RUNNER} />
        </g>
        <g className="rp-tables" data-on={mode === 'hall' ? 'true' : 'false'}>
          {HALL_TABLES.map((tb, i) => (
            <path key={i} className="rpd-top" transform={`translate(${tb.x} ${tb.y})`} d={hallTable(i, 0)} />
          ))}
        </g>
        {/* ruler under the long table: 1 m = 118 units */}
        <g className="rp-ruler" data-on={mode === 'patterns' ? 'true' : 'false'} aria-hidden="true">
          <path d={RULER} />
          <text x={SVG_W / 2} y={SHOP_TABLE.y + SHOP_TABLE.h + 58} textAnchor="middle">
            {t('private.scapeLength', { defaultValue: '5.4 m' })}
          </text>
        </g>
        {Array.from({ length: MAX_PLACES }, (_, i) => {
          const p = places[i];
          if (!p) return null;
          const art = PLACE_ART[i]!;
          return (
            <g key={i} className="rp-place" style={{ transform: `translate(${p.x}px, ${p.y}px) scale(${scale})`, '--i': i } as CSSProperties}>
              <g className="rpd-land">
                <g className="rp-place-in">
                  <path d={art.charger} className="rp-charger" />
                  <path d={art.dish} className="rp-dish" />
                  <path d={p.side < 0 ? art.glassN : art.glassS} className="rp-glass" />
                  <path d={art.cutlery} className="rp-cutlery" />
                </g>
              </g>
            </g>
          );
        })}
        {Array.from({ length: MAX_CANDLES }, (_, j) => {
          const c = candles[j];
          if (!c) return null;
          const art = CANDLE_ART[j]!;
          return (
            <g key={j} className="rp-candle" style={{ transform: `translate(${c.x}px, ${c.y}px)`, '--i': j } as CSSProperties}>
              <path d={art.halo} className="rp-halo" />
              <path d={art.flame} className="rp-flame" />
              <path d={art.wick} className="rpd-wick" />
            </g>
          );
        })}
      </svg>
    </div>
  );
}

// ── where every picture goes ─────────────────────────────────────────────

const HEAD: readonly Spot[] = [
  { n: 'eagle', x: -2, y: -1, w: 46, mx: -3, my: 0, mw: 90, r: -2, d: 1, m: 'sway', cap: true, eager: true },
  { n: 'gumley', x: 54, y: -2, w: 15, mx: 66, my: 0, mw: 34, d: 2, m: 'swing', cap: true, eager: true },
  { n: 'hals', x: 59, y: 30, w: 34, mx: 16, my: 72, mw: 80, r: 4, d: 3, m: 'drift', cap: true, eager: true },
  { n: 'brass', x: 84, y: -3, w: 14, mx: 2, my: 56, mw: 30, d: 1, m: 'swing', cap: true },
  { n: 'luster', x: 41, y: 2, w: 7, mx: 80, my: 46, mw: 16, d: 2, m: 'swing', cap: true },
  { n: 'festoon', x: -1, y: 16, w: 7, mx: -2, my: 50, mw: 13, d: 2, m: 'hang', cap: true },
  { n: 'fireworks', x: 46, y: 74, w: 30, mx: -2, my: 55, mw: 70, r: -3, d: 4, m: 'drift', cap: true },
  { n: 'moreau', x: 78, y: 72, w: 22, mx: 36, my: 60, mw: 50, r: 6, d: 2, m: 'bob', cap: true },
  { n: 'hiroshige', x: 2, y: 70, w: 15, mx: 60, my: 88, mw: 40, r: -8, d: 3, m: 'drift', cap: true },
];
const SPLIT: readonly Spot[] = [
  { n: 'peacock', x: 44, y: -4, w: 15, mx: 58, my: -1, mw: 40, d: 2, m: 'bob', cap: true },
  { n: 'flegel', x: -3, y: 74, w: 20, mx: -6, my: 47, mw: 52, r: -5, d: 1, m: 'drift', cap: true },
  { n: 'oudry', x: 86, y: 2, w: 15, mx: 66, my: 40, mw: 36, r: 7, d: 3, m: 'drift', cap: true },
  { n: 'moillon', x: 34, y: 82, w: 19, mx: 50, my: 86, mw: 50, r: 3, d: 2, m: 'bob', cap: true },
  { n: 'rose', x: 92, y: 52, w: 10, mx: 76, my: 64, mw: 26, d: 2, m: 'sway', cap: true },
];
const SPLIT_FORE: readonly Spot[] = [
  { n: 'pineapple', x: 40, y: 28, w: 5, mx: 88, my: 22, mw: 12, d: 3, m: 'sway', cap: true },
  { n: 'partridge', x: 2, y: 2, w: 10, mx: 2, my: 21, mw: 28, d: 2, m: 'bob' },
  { n: 'salt', x: 50, y: 60, w: 7, mx: 70, my: 54, mw: 24, r: -6, d: 3, m: 'drift' },
  { n: 'boulton', x: 80, y: 88, w: 11, mx: 4, my: 80, mw: 30, d: 2, m: 'swing', cap: true },
];
const FEAST: readonly Spot[] = [
  { n: 'deheem', x: 58, y: -3, w: 30, mx: 30, my: 0, mw: 72, r: 3, d: 1, m: 'drift', cap: true },
  { n: 'tulips', x: -2, y: 4, w: 12, mx: -4, my: 2, mw: 30, d: 2, m: 'sway', cap: true },
  { n: 'meissonnier', x: 40, y: 40, w: 16, mx: 58, my: 30, mw: 44, d: 2, m: 'bob', cap: true },
  { n: 'auguste', x: 76, y: 50, w: 20, mx: -6, my: 46, mw: 52, d: 4, m: 'drift', cap: true },
  { n: 'strada', x: 90, y: 22, w: 9, mx: 80, my: 16, mw: 22, d: 1, m: 'sway', cap: true },
  { n: 'boyvin', x: 2, y: 56, w: 10, mx: 72, my: 58, mw: 26, d: 3, m: 'bob', cap: true },
  { n: 'bosschaert', x: 20, y: 82, w: 12, mx: -3, my: 70, mw: 34, r: -4, d: 2, m: 'sway', cap: true },
  { n: 'peeters', x: 84, y: 78, w: 13, mx: 64, my: 82, mw: 36, r: 5, d: 1, m: 'drift', cap: true },
  { n: 'dietzsch', x: 48, y: 86, w: 11, mx: 30, my: 92, mw: 30, r: -3, d: 3, m: 'bob', cap: true },
];
const FEAST_FORE: readonly Spot[] = [
  { n: 'crayfish', x: 33, y: 2, w: 9, mx: 4, my: 24, mw: 24, r: 20, d: 3, m: 'crawl', cap: true },
  { n: 'export', x: 52.5, y: 74, w: 7.5, mx: 66, my: 44, mw: 28, d: 2, m: 'bob', cap: true },
  { n: 'centerpiece', x: 1, y: 38, w: 8, mx: 2, my: 62, mw: 26, d: 3, m: 'drift', cap: true },
  { n: 'nautilus', x: 92, y: 62, w: 7, mx: 82, my: 74, mw: 18, d: 2, m: 'sway' },
  { n: 'tulipvase', x: 64, y: 92, w: 7, mx: 8, my: 96, mw: 18, d: 3, m: 'bob' },
];
const TOAST: readonly Spot[] = [
  { n: 'toast', x: 60, y: 2, w: 20, mx: 38, my: 0, mw: 58, r: 4, d: 2, m: 'drift', cap: true },
  { n: 'harbour', x: 82, y: 14, w: 17, mx: -4, my: 4, mw: 44, r: -5, d: 1, m: 'bob', cap: true },
  { n: 'fishmarket', x: -2, y: 2, w: 16, mx: 60, my: 24, mw: 42, r: 6, d: 3, m: 'drift', cap: true },
  { n: 'square', x: 26, y: 56, w: 14, mx: -4, my: 42, mw: 40, r: -4, d: 2, m: 'bob', cap: true },
  { n: 'market', x: 82, y: 56, w: 16, mx: 62, my: 56, mw: 42, r: 3, d: 1, m: 'drift', cap: true },
  { n: 'hurdygurdy', x: 2, y: 40, w: 12, mx: 2, my: 70, mw: 34, r: -3, d: 2, m: 'sway', cap: true },
  { n: 'dusart', x: 46, y: 80, w: 15, mx: 60, my: 78, mw: 40, r: 5, d: 3, m: 'drift', cap: true },
  { n: 'flame', x: 64, y: 40, w: 15, mx: 30, my: 34, mw: 42, r: -6, d: 4, m: 'bob', cap: true },
  { n: 'orionflame', x: 6, y: 80, w: 14, mx: 30, my: 90, mw: 40, r: 4, d: 2, m: 'drift', cap: true },
  { n: 'pheasant', x: 90, y: 74, w: 10, mx: 74, my: 92, mw: 26, d: 1, m: 'sway', cap: true },
];
const TOAST_FORE: readonly Spot[] = [
  { n: 'horn', x: 40, y: 38, w: 14, mx: 2, my: 30, mw: 40, r: -12, d: 1, m: 'sway', cap: true },
  { n: 'lute', x: 92, y: 40, w: 7, mx: 84, my: 44, mw: 16, r: 10, d: 2, m: 'swing' },
  { n: 'goblet', x: 1, y: 56, w: 6, mx: 84, my: 12, mw: 16, d: 3, m: 'bob', cap: true },
  { n: 'punch', x: 30, y: 80, w: 9, mx: 6, my: 58, mw: 26, d: 2, m: 'drift', cap: true },
];
const ASK: readonly Spot[] = [
  { n: 'shell', x: 70, y: 2, w: 20, mx: 40, my: 0, mw: 56, r: -6, d: 2, m: 'drift', cap: true },
  { n: 'siren', x: -1, y: 4, w: 9, mx: -2, my: 4, mw: 24, d: 1, m: 'swing', cap: true },
  { n: 'candlesticks', x: 82, y: 56, w: 15, mx: 56, my: 66, mw: 42, d: 2, m: 'bob', cap: true },
  { n: 'verdure', x: 92, y: 10, w: 6, mx: 86, my: 26, mw: 13, d: 1, m: 'hang', cap: true },
  { n: 'schongauer', x: 28, y: 76, w: 22, mx: -6, my: 82, mw: 60, r: 4, d: 3, m: 'drift', cap: true },
];
const ASK_FORE: readonly Spot[] = [
  { n: 'parrot', x: 50, y: -3, w: 7, mx: 80, my: 44, mw: 18, d: 3, m: 'sway', cap: true },
  { n: 'dice', x: 4, y: 64, w: 6, mx: 4, my: 52, mw: 16, r: -8, d: 2, m: 'bob', cap: true },
  { n: 'lobster', x: 60, y: 88, w: 14, mx: 50, my: 94, mw: 40, r: 8, d: 3, m: 'crawl', cap: true },
];

/** The toast's speech balloon: a rough lump with a lumpy tail, both of wobbling straight steps. */
// the balloon is drawn tail first: the body's fill then covers the tail's root, so no tail stroke crosses the words
const BALLOON_TAIL =
  wobbleLine({ seed: 132, x1: 140, y1: 140, x2: 70, y2: 216, amp: 4, step: 4 }) +
  wobbleLine({ seed: 133, x1: 70, y1: 216, x2: 190, y2: 150, amp: 4, step: 4 }).replace(/^M/, 'L') +
  'Z';
const BALLOON = blobPath({ seed: 131, cx: 200, cy: 98, r: 92, aspect: 2.05, roughness: 0.27, spikes: 0.1, points: 180 });

/**
 * A section's top edge, torn: the section is clipped to a ragged line across its top and laid over the section above,
 * so no band meets the next along a straight seam. `y` values are in px, so the tear keeps its depth at any height.
 */
function tornTop(seed: number) {
  const rnd = rng(seed);
  const n = 64;
  const top = Array.from({ length: n + 1 }, (_, i) => `${((i / n) * 100).toFixed(1)}% ${(4 + rnd() * 26 + (i % 2) * rnd() * 10).toFixed(1)}px`);
  return `polygon(${top.join(', ')}, 100% 100%, 0% 100%)`;
}

// ── the page ─────────────────────────────────────────────────────────────

const ROMAN = ['I', 'II', 'III', 'IV'] as const;
const RANSOM = ['cherry', 'lime', 'violet', 'saffron', 'turquoise', 'rose'] as const;

/**
 * Idle when unseen: a section more than a screen away from the viewport gets `data-idle`, and the stylesheet pauses
 * every at-rest animation inside it (sixty-odd pictures sway and bob; nothing should move where nobody can see it).
 * Server HTML has no attribute, so without script everything simply runs, and under Still nothing runs anyway.
 */
function useIdleSections(root: RefObject<HTMLDivElement | null>) {
  useEffect(() => {
    const el = root.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) e.target.toggleAttribute('data-idle', !e.isIntersecting);
      },
      { rootMargin: '100% 0px' },
    );
    el.querySelectorAll('.rpd-sec, .rpd-garland').forEach((s) => io.observe(s));
    return () => io.disconnect();
  }, [root]);
}

export function PrivateDiningPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const root = useRef<HTMLDivElement>(null);
  useIdleSections(root);
  const kr = useKronor();
  const cap = privateCaptions(t);
  const [mode, setMode] = useState<DiningMode>('patterns');
  const [guests, setGuests] = useState(8);
  const [occasion, setOccasion] = useState<Occasion>('birthday');

  const lim = DINING[mode];
  const choose = (m: DiningMode) => {
    setMode(m);
    setGuests((g) => clampGuests(m, m === 'hall' ? Math.max(g, 14) : Math.min(g, 10)));
  };
  const step = (d: number) => setGuests((g) => clampGuests(mode, g + d));

  const modeName = mode === 'patterns' ? t('private.optPatterns', { defaultValue: 'The pattern shop' }) : t('private.optHall', { defaultValue: 'The whole hall' });
  const rule =
    mode === 'patterns'
      ? t('private.ruleShop', { defaultValue: 'No room fee. Any service night, Wednesday to Saturday.' })
      : t('private.ruleHall', { defaultValue: 'Minimum fourteen. Tuesdays only, from 19:00.' });
  const mailto = `mailto:${MAIL}?subject=${encodeURIComponent(t('private.mailSubject', { defaultValue: 'Private dining: {{mode}}, {{n}} guests', mode: modeName, n: guests }))}&body=${encodeURIComponent(
    t('private.mailBody', { defaultValue: 'Room: {{mode}}\nGuests: {{n}}\nDate: \nAllergies: \n', mode: modeName, n: guests }),
  )}`;

  const options: { id: DiningMode; title: string; body: string; facts: [string, string][] }[] = [
    {
      id: 'patterns',
      title: t('private.optPatterns', { defaultValue: 'The pattern shop' }),
      body: t('private.optPatternsBody', {
        defaultValue: 'A room of your own off the hall, among the foundry’s 212 bending templates, with its own door to the bath. Either seating, Wednesday to Saturday.',
      }),
      facts: [
        [t('private.guests', { defaultValue: 'Guests' }), t('private.patternsGuests', { defaultValue: '6 to 10' })],
        [t('private.price', { defaultValue: 'Price' }), t('private.patternsPrice', { defaultValue: '{{price}} a guest, no room fee', price: kr(totalSek(1)) })],
        [t('private.when', { defaultValue: 'When' }), t('private.patternsWhen', { defaultValue: 'Wed–Sat, 17:30 or 20:45' })],
      ],
    },
    {
      id: 'hall',
      title: t('private.optHall', { defaultValue: 'The whole hall' }),
      body: t('private.optHallBody', {
        defaultValue: 'On Tuesdays the room is otherwise dark. Take all twenty-two chairs, one seating from 19:00, with the menu and the pairing the same as on every other night.',
      }),
      facts: [
        [t('private.guests', { defaultValue: 'Guests' }), t('private.hallGuests', { defaultValue: '14 to 22' })],
        [t('private.price', { defaultValue: 'Price' }), t('private.hallPrice', { defaultValue: '{{price}} a guest, minimum fourteen', price: kr(totalSek(1)) })],
        [t('private.when', { defaultValue: 'When' }), t('private.hallWhen', { defaultValue: 'Tuesdays, from 19:00' })],
      ],
    },
  ];
  const steps = [
    t('private.step1', { defaultValue: 'Write to bord@rebarochrutabaga.se with a date, the number of guests and any allergies. Eight weeks’ notice is usual; less sometimes works.' }),
    t('private.step2', { defaultValue: 'We answer within two working days with the date held for a week.' }),
    t('private.step3', { defaultValue: 'A deposit of 500 kronor a guest confirms it, refundable up to fourteen days before.' }),
    t('private.step4', { defaultValue: 'Ten days before, we ask for the final number and the allergies again. The kitchen plans the bath from that list.' }),
  ];

  const card = menuCard(guests);
  const plan = seatingPlan(mode, guests);
  const seatNote =
    plan.mode === 'patterns'
      ? t('private.max.seatShop', {
          defaultValue: '{{north}} along the bath side, {{south}} along the template wall, {{c}} candles down the runner. The host takes the end nearest the bath door, so the cooks pass behind nobody.',
          north: plan.north,
          south: plan.south,
          c: plan.candles,
        })
      : t('private.max.seatHall', {
          defaultValue: '{{tables}} of the six tables laid, seating {{list}}. A candle on every table, laid or not, and {{spare}} chairs left by the wall.',
          tables: plan.tables,
          list: plan.perTable.filter((k) => k > 0).join(', '),
          spare: plan.spare,
        });
  const toast = houseToast(occasion, t);
  const customs = tableCustoms(t);
  const title = t('private.title', { defaultValue: 'A room to yourselves.' });
  const words = title.split(' ');
  const lede = t('private.lede', {
    defaultValue: 'The same nine courses, the same bath, the same candle, with the door closed. Ten in the pattern shop on any service night, or twenty-two in the hall on a Tuesday.',
  });
  // The lede, broken into fragments at its commas and full stops: each fragment is set in its own way.
  const ledeBits = lede.match(/[^,.;]+[,.;]?/g) ?? [lede];
  const toastTitle = t('private.max.toastTitle', { defaultValue: 'Raise the first glass.' });
  const ribbon = (copy: number) => (
    <span className="rpd-ribbon-run" key={copy}>
      {COURSES.map((c) => (
        <span key={c.id} className="rpd-ribbon-item">
          {courseText(c.id, t).name} <span className="rpd-ribbon-mark">❦</span>{' '}
        </span>
      ))}
    </span>
  );

  return (
    <div ref={root} className="rp-page rp-p-private" style={GROUND_VARS}>
      {/* ── the head: the ceiling of the banquet ── */}
      <header className="rpd-sec rpd-head">
        <Ground name="diningroom" seed={11} eager />
        <Slabs
          slabs={[
            { seed: 101, cx: 16, cy: 30, r: 22, aspect: 1.5, fill: 'cherry' },
            { seed: 102, cx: 88, cy: 26, r: 20, aspect: 1.2, fill: 'violet' },
            { seed: 103, cx: 62, cy: 88, r: 18, aspect: 1.8, fill: 'saffron' },
            { seed: 104, cx: 6, cy: 90, r: 16, aspect: 1.3, fill: 'lime' },
          ]}
        />
        <Layer spots={HEAD} seed={10} className="rpd-mid" captions={cap} />
        <p className="rpd-letterhead">
          <Field seed={21} tear={6} paper="senses" />
          <span>{t('private.letterhead', { defaultValue: 'Rebar & Rutabaga · Verkstadsgatan 4 · Göteborg' })}</span>
        </p>
        <div className="rpd-title-block">
          <p className="rpd-kicker">
            <PathWords seed={22} id="rpd-kick-path" className="rpd-kick-svg">
              {t('private.kicker', { defaultValue: 'Private dining' })}
            </PathWords>
          </p>
          <h1 className="rpd-title">
            <Field seed={23} tear={3} />
            <Splash seed={24} kind="splat" className="rpd-title-splat" />
            <span className="rpd-title-words" dir="auto">
              {words
                .map((w, i) => (
                  <span key={i} className="rpd-word" style={{ '--i': i, '--rot': `${((i * 47) % 23) - 11}deg`, '--dx': `${((i * 37) % 13) - 6}` } as CSSProperties}>
                    {w}
                  </span>
                ))
                .flatMap((el, i) => (i < words.length - 1 ? [el, ' '] : [el]))}
            </span>
          </h1>
          <p className="rpd-lede">
            {ledeBits.map((b, i) => (
              <span key={i} className={`rpd-frag rpd-frag-${i % 5}`}>
                <Field seed={30 + i} tear={4} paper={i % 2 ? 'senses' : 'napkin'} />
                <span>{b.trim()}</span>{' '}
              </span>
            ))}
          </p>
        </div>
        <div className="rpd-ribbon" aria-hidden="true">
          <svg className="rpd-ribbon-shape" viewBox="0 0 1000 60" preserveAspectRatio="none" focusable="false">
            <path d={ribbonPath({ seed: 26, x1: -10, y1: 30, x2: 1010, y2: 30, w: 46, amp: 6 })} />
          </svg>
          <div className="rpd-ribbon-track">
            {ribbon(0)}
            {ribbon(1)}
          </div>
        </div>
      </header>

      <Garland seed={7} className="rpd-garland-a" />

      {/* ── the table and the rooms ── */}
      <div className="rpd-sec rp-split" style={{ clipPath: tornTop(211) }}>
        <Ground name="bnapkin" seed={24} />
        <Slabs
          slabs={[
            { seed: 201, cx: 88, cy: 12, r: 18, aspect: 1.5, fill: 'forest' },
            { seed: 202, cx: 8, cy: 44, r: 16, aspect: 1.1, fill: 'turquoise' },
            { seed: 203, cx: 94, cy: 72, r: 16, aspect: 1.3, fill: 'cherry' },
            { seed: 204, cx: 36, cy: 96, r: 18, aspect: 1.8, fill: 'magenta' },
          ]}
        />
        <Layer spots={SPLIT} seed={200} className="rpd-mid" captions={cap} />
        <section className="rp-table-side" aria-label={t('private.tableLabel', { defaultValue: 'The table, laid for your number' })}>
          <div className="rpd-scape-wrap">
            <Field seed={41} tear={2} />
            <Tape seed={47} className="rpd-tape-a" />
            <Tape seed={48} className="rpd-tape-b" />
            <Tablescape mode={mode} guests={guests} />
          </div>
          <div className="rp-stepper" role="group" aria-label={t('private.stepperLabel', { defaultValue: 'Number of guests' })}>
            <button type="button" className="rp-step-btn" onClick={() => step(-1)} disabled={guests <= lim.min} aria-label={t('private.fewer', { defaultValue: 'One guest fewer' })}>
              <span className="rpd-btn-blob" aria-hidden="true" style={{ clipPath: starburstCss({ seed: 42, rays: 15, inner: 0.78, jitter: 0.2 }) }} />
              <span className="rpd-btn-glyph">−</span>
            </button>
            <p className="rp-count">
              <Splash seed={43} kind="splat" className="rpd-count-splat" />
              <b>
                <bdi>{guests}</bdi>
              </b>
              <span>{t('private.guestsWord', { defaultValue: 'guests' })}</span>
            </p>
            <button type="button" className="rp-step-btn" onClick={() => step(1)} disabled={guests >= lim.max} aria-label={t('private.more', { defaultValue: 'One guest more' })}>
              <span className="rpd-btn-blob" aria-hidden="true" style={{ clipPath: starburstCss({ seed: 44, rays: 17, inner: 0.78, jitter: 0.2 }) }} />
              <span className="rpd-btn-glyph">+</span>
            </button>
          </div>
          <div className="rp-outputs" aria-live="polite" aria-atomic="true">
            <Field seed={45} tear={1.8} />
            <p className="rp-total">
              <span className="rp-out-k">{t('private.totalLabel', { defaultValue: 'Nine courses for {{n}}', n: guests })}</span>
              <bdi>{kr(totalSek(guests))}</bdi>
            </p>
            <p className="rp-out-row">
              <span>{t('private.depositLabel', { defaultValue: 'Deposit to confirm' })}</span>
              <bdi>{kr(depositSek(guests))}</bdi>
            </p>
            <p className="rp-out-row">
              <span>{t('private.ruleLabel', { defaultValue: 'The rule' })}</span>
              <span>{rule}</span>
            </p>
          </div>
          <p className="rp-out-small rpd-tag">
            <svg className="rpd-tag-shape" viewBox="0 0 300 110" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path className="rpd-tag-string" d={wobbleLine({ seed: 49, x1: 0, y1: 20, x2: 34, y2: 52, amp: 3, step: 3 })} />
              <path className="rpd-tag-card" transform="translate(44 6)" d={tornRectPath({ seed: 50, w: 250, h: 96, tear: 4, perSide: 40 })} />
              <path className="rpd-tag-hole" d={blobPath({ seed: 51, cx: 60, cy: 54, r: 7, roughness: 0.3, spikes: 0.1 })} />
            </svg>
            <span className="rpd-tag-words">
              {t('private.perGuest', { defaultValue: '{{price}} a guest, {{dep}} of it as deposit.', price: kr(totalSek(1)), dep: kr(DEPOSIT_SEK) })}
            </span>
          </p>
          <div className="rpd-seat" data-seating={mode}>
            <Field seed={46} tear={1.4} />
            <Tape seed={52} className="rpd-tape-c" />
            <p className="rpd-seat-k">{t('private.max.seatKicker', { defaultValue: 'How it is seated' })}</p>
            <p className="rpd-seat-body">{seatNote}</p>
          </div>
        </section>

        <div className="rpd-rooms">
          <fieldset className="rp-opts">
            <legend className="rpd-legend">
              <Field seed={53} tear={6} paper="senses" />
              <span>{t('private.optTitle', { defaultValue: 'Choose the room.' })}</span>
            </legend>
            {options.map((o, k) => (
              <label key={o.id} className={`rp-opt rpd-opt-${k}`} data-on={mode === o.id ? 'true' : 'false'}>
                <Field seed={54 + k * 3} tear={2.2} />
                <input type="radio" name="rp-room" value={o.id} checked={mode === o.id} onChange={() => choose(o.id)} />
                <span className="rp-opt-head">
                  <svg className="rp-opt-mark" viewBox="0 0 40 40" aria-hidden="true" focusable="false">
                    <path className="rpd-mark-ring" d={blobPath({ seed: 60 + k, cx: 20, cy: 20, r: 14, roughness: 0.26, spikes: 0.12 })} />
                    {mode === o.id ? <path className="rpd-mark-dot" d={starburstPath({ seed: 70 + k, cx: 20, cy: 20, r: 9, rays: 9, inner: 0.5 })} /> : null}
                  </svg>
                  <span className="rp-opt-title">{o.title}</span>
                </span>
                {mode === o.id ? (
                  <span className="rp-opt-on rpd-stamp" aria-hidden="true">
                    <span className="rpd-stamp-ring" style={{ clipPath: starburstCss({ seed: 80 + k, rays: 22, inner: 0.86, jitter: 0.12 }) }} />
                    <span className="rpd-stamp-words">{t('private.laid', { defaultValue: 'Laid on the table' })}</span>
                  </span>
                ) : null}
                <span className="rp-opt-body">{o.body}</span>
                <span className="rp-opt-facts">
                  {o.facts.map(([fk, v]) => (
                    <span key={fk} className="rpd-fact">
                      <span className="rp-fk">{fk}</span> {v}
                    </span>
                  ))}
                </span>
              </label>
            ))}
          </fieldset>
        </div>
        <Layer spots={SPLIT_FORE} seed={260} className="rpd-fore" captions={cap} />
      </div>

      <Garland seed={19} className="rpd-garland-b" />

      {/* ── the menu card for this many, and what the deposit covers ── */}
      <section className="rpd-sec rpd-feast" aria-labelledby="rpd-card-h" style={{ clipPath: tornTop(311) }}>
        <Ground name="snyders" seed={37} />
        <Slabs
          slabs={[
            { seed: 301, cx: 14, cy: 16, r: 18, aspect: 1.4, fill: 'peacock' },
            { seed: 302, cx: 90, cy: 34, r: 16, aspect: 1.2, fill: 'tangerine' },
            { seed: 303, cx: 30, cy: 82, r: 16, aspect: 1.6, fill: 'violet' },
            { seed: 304, cx: 76, cy: 92, r: 14, aspect: 1.5, fill: 'turquoise' },
          ]}
        />
        <Layer spots={FEAST} seed={300} className="rpd-mid" captions={cap} />

        <article className="rpd-card" data-guests={guests}>
          <Field seed={71} tear={1.6} />
          <Tape seed={72} className="rpd-tape-d" />
          <Margin names={['grapes', 'ladle']} seed={73} className="rpd-margin-card" />
          <p className="rpd-card-kicker">{t('private.max.cardKicker', { defaultValue: 'Bill of fare' })}</p>
          <h2 id="rpd-card-h" className="rpd-card-title">
            {t('private.max.cardTitle', { defaultValue: 'Printed for {{n}} at {{room}}', n: guests, room: modeName })}
          </h2>
          <ol className="rpd-card-courses">
            {COURSES.map((c) => (
              <li key={c.id}>
                <span className="rpd-card-no" aria-hidden="true">
                  {c.no}
                </span>
                <span className="rpd-card-name">{courseText(c.id, t).name}</span>
                <span className="rpd-card-times">
                  <bdi>× {guests}</bdi>
                </span>
              </li>
            ))}
          </ol>
          <dl className="rpd-card-facts">
            {(
              [
                [t('private.max.cardPlates', { defaultValue: 'Plates from the pass' }), String(card.plates)],
                [t('private.max.cardPours', { defaultValue: 'Glasses with a pairing' }), String(card.pours)],
                [t('private.max.cardRounds', { defaultValue: 'Trips a course' }), String(card.rounds)],
                [t('private.max.cardTotal', { defaultValue: 'Menu alone' }), kr(card.total)],
                [t('private.max.cardWine', { defaultValue: 'With the wine' }), kr(card.withWine)],
                [t('private.max.cardJuice', { defaultValue: 'With the juices' }), kr(card.withJuice)],
              ] as const
            ).map(([k, v], i) => (
              <div key={k} className={`rpd-cf rpd-cf-${i}`}>
                <dt>{k}</dt>
                <dd>
                  <bdi>{v}</bdi>
                </dd>
              </div>
            ))}
          </dl>
          <p className="rpd-card-foot">
            {t('private.max.cardFoot', {
              defaultValue: 'Two carry from the pass, two plates a hand, so each course reaches all {{n}} places in {{r}} trips. The pairings are poured eight times for nine courses.',
              n: guests,
              r: card.rounds,
            })}
          </p>
        </article>

        <section className="rpd-deposit" aria-labelledby="rpd-dep-h">
          <Field seed={81} tear={2.2} paper="senses" />
          <Margin names={['key', 'purse', 'coin']} seed={84} className="rpd-margin-dep" />
          <p className="rpd-dep-stamp" aria-hidden="true">
            <span className="rpd-stamp-ring" style={{ clipPath: starburstCss({ seed: 82, rays: 24, inner: 0.84, jitter: 0.14 }) }} />
            <span className="rpd-stamp-words">{kr(DEPOSIT_SEK)}</span>
          </p>
          <p className="rpd-note-k">{t('private.max.depKicker', { defaultValue: 'The deposit' })}</p>
          <h2 id="rpd-dep-h" className="rpd-h2">
            {t('private.max.depTitle', { defaultValue: 'What the deposit covers' })}
          </h2>
          <span className="rpd-flow" aria-hidden="true">
            <Img name="lobster" seed={83} sizes="(max-width: 800px) 40vw, 14vw" />
          </span>
          <p className="rpd-dep-share">
            {t('private.max.depShare', {
              defaultValue: '{{dep}} a guest, about {{pct}} per cent of the menu. For {{n}} guests, {{total}}.',
              dep: kr(DEPOSIT_SEK),
              pct: depositShare(),
              n: guests,
              total: kr(depositSek(guests)),
            })}
          </p>
          <ul className="rpd-dep-list">
            {depositLines(t, kr(DEPOSIT_SEK), kr(totalSek(1))).map((d, k) => (
              <li key={d.id} data-dep={d.id}>
                <svg className="rpd-dep-seal" viewBox="0 0 40 40" aria-hidden="true" focusable="false">
                  <path d={k % 2 ? starburstPath({ seed: 90 + k, cx: 20, cy: 20, r: 16, rays: 11, inner: 0.62 }) : blobPath({ seed: 90 + k, cx: 20, cy: 20, r: 14, roughness: 0.3, spikes: 0.16 })} />
                </svg>
                <b>{d.head}</b> <span>{d.body}</span>
              </li>
            ))}
          </ul>
        </section>
        <Layer spots={FEAST_FORE} seed={360} className="rpd-fore" captions={cap} />
      </section>

      <Garland seed={31} className="rpd-garland-c" />

      {/* ── the toast ── */}
      <section className="rpd-sec rpd-toast" aria-labelledby="rpd-toast-h" style={{ clipPath: tornTop(411) }}>
        <Ground name="orion" seed={42} />
        <span className="rpd-ground-strip" aria-hidden="true">
          <Img name="garthwaite" seed={400} sizes="20vw" />
        </span>
        <Slabs
          slabs={[
            { seed: 401, cx: 86, cy: 18, r: 16, aspect: 1.3, fill: 'rose' },
            { seed: 402, cx: 10, cy: 30, r: 16, aspect: 1.2, fill: 'forest' },
            { seed: 403, cx: 18, cy: 92, r: 16, aspect: 1.5, fill: 'saffron' },
            { seed: 404, cx: 92, cy: 86, r: 14, aspect: 1.2, fill: 'magenta' },
          ]}
        />
        <Layer spots={TOAST} seed={410} className="rpd-mid" captions={cap} />
        <div className="rpd-toast-main">
          <p className="rpd-note-k rpd-note-k-toast">
            <Field seed={111} tear={5} paper="senses" />
            <span>{t('private.max.toastKicker', { defaultValue: 'A toast for the occasion' })}</span>
          </p>
          <h2 id="rpd-toast-h" className="rpd-ransom">
            {toastTitle.split(' ').map((w, i) => (
              <span key={i} className={`rpd-rw rpd-rw-${RANSOM[i % RANSOM.length]}`} style={{ '--rot': `${((i * 53) % 15) - 7}deg` } as CSSProperties}>
                {w}
              </span>
            ))}
          </h2>
          <fieldset className="rpd-occ">
            <legend className="rpd-occ-legend">
              <Field seed={112} tear={5} />
              <span>{t('private.max.occLegend', { defaultValue: 'The occasion' })}</span>
            </legend>
            {OCCASIONS.map((o, k) => (
              <label key={o} className={`rpd-occ-opt rpd-occ-${k}`} data-on={occasion === o ? 'true' : 'false'}>
                <span className="rpd-occ-blob" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 120 + k, roughness: 0.16, spikes: 0.05 }) }} />
                <input type="radio" name="rpd-occasion" value={o} checked={occasion === o} onChange={() => setOccasion(o)} />
                <span className="rpd-occ-name">
                  {occasion === o ? <span aria-hidden="true">✓ </span> : null}
                  {houseToast(o, t).name}
                </span>
              </label>
            ))}
          </fieldset>
          <blockquote className="rpd-said" aria-live="polite">
            <svg className="rpd-balloon" viewBox="0 0 400 220" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path d={BALLOON_TAIL} />
              <path d={BALLOON} />
            </svg>
            <p className="rpd-said-words">{toast.toast}</p>
          </blockquote>
          <p className="rpd-said-who">
            <Field seed={132} tear={3} paper="senses" />
            <span>{toast.who}</span>
          </p>
          <p className="rpd-said-note">
            <Field seed={133} tear={3} />
            <span>{t('private.max.toastNote', { defaultValue: 'The toasts and the table notes are the house’s own. The customs beside them are Sweden’s.' })}</span>
          </p>
        </div>
        <ul className="rpd-customs" aria-label={t('private.max.customsLabel', { defaultValue: 'How Sweden raises a glass, and Göteborg at table' })}>
          {customs.map((c, k) => (
            <li key={c.id} className={`rpd-custom rpd-custom-${k}`} data-custom={c.id}>
              <Field seed={140 + k * 3} tear={3.2} paper={k % 2 ? 'senses' : 'napkin'} />
              <Arrow seed={160 + k} flip={k % 2 === 1} className={`rpd-arrow-${k}`} />
              <b className={c.id === 'skal' ? 'rpd-skal' : undefined}>{c.head}</b>
              <span>{c.body}</span>
            </li>
          ))}
        </ul>
        <Layer spots={TOAST_FORE} seed={470} className="rpd-fore" captions={cap} />
      </section>

      <Garland seed={43} className="rpd-garland-d" />

      {/* ── the four steps and the way to write ── */}
      <section aria-labelledby="rp-ask" className="rpd-sec rp-ask" style={{ clipPath: tornTop(511) }}>
        <Ground name="linen" seed={58} />
        <Slabs
          slabs={[
            { seed: 501, cx: 82, cy: 20, r: 18, aspect: 1.4, fill: 'cherry' },
            { seed: 502, cx: 12, cy: 60, r: 18, aspect: 1.3, fill: 'saffron' },
            { seed: 503, cx: 64, cy: 92, r: 16, aspect: 1.8, fill: 'lime' },
          ]}
        />
        <Layer spots={ASK} seed={500} className="rpd-mid" captions={cap} />
        <div className="rpd-ask-sheet">
          <p className="rpd-ask-k">
            <span className="rpd-vert">{t('private.askKicker', { defaultValue: 'How to ask' })}</span>
          </p>
          <h2 id="rp-ask" className="rpd-h2 rpd-ask-title">
            <Field seed={161} tear={3} />
            <svg className="rpd-scribble" viewBox="0 0 300 30" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path d={scribblePath({ seed: 162, x: 4, y: 4, w: 292, h: 22, loops: 11 })} />
            </svg>
            <span>{t('private.askTitle', { defaultValue: 'Four steps, by email.' })}</span>
          </h2>
          <ol className="rp-steps">
            {steps.map((s, i) => (
              <li key={i} className={`rpd-step rpd-step-${i}`}>
                <Field seed={170 + i * 5} tear={2.4} paper={i % 2 ? 'senses' : 'napkin'} />
                <span className="rp-step-n" aria-hidden="true">
                  {ROMAN[i]}
                </span>
                <p>{s}</p>
              </li>
            ))}
          </ol>
        </div>
        <footer className="rp-sign">
          <Field seed={181} tear={2.4} />
          <p className="rp-closing">{t('private.closingLine', { defaultValue: 'Tell us the date. We will lay the table.' })}</p>
          <a href={mailto} className="rpd-write">
            <span className="rpd-btn-blob" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 182, roughness: 0.1, spikes: 0.04 }) }} />
            <span className="rpd-write-words">{t('private.write', { defaultValue: 'Write to the house' })}</span>
          </a>
          <p className="rp-sign-small">{t('private.writeNote', { defaultValue: 'The message opens with your room and number already in it.' })}</p>
        </footer>
        <Layer spots={ASK_FORE} seed={560} className="rpd-fore" captions={cap} />
      </section>
    </div>
  );
}
