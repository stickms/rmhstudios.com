/* eslint-disable jsx-a11y/no-redundant-roles -- the stacked-ticket layout sets display:block on table parts, which drops the native table semantics in Safari; the explicit roles restore them */
/**
 * The kitchen, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Kitchen"): a market
 * bazaar crossed with a Dutch Golden Age still life and a railway signal box, with tinned-goods labels, botanical
 * vegetables and a four-thousand-year-old ration tablet thrown in. Tomato, teal, lemon, ultramarine and plum fight
 * across torn fields; every picture is cut out or masked by a blob; nothing is a straight rule or a circle.
 *
 * It keeps everything the plain kitchen had: the ticket rail on the pass with the seating clipped across, one docket
 * per course (when it leaves the pass, its size, what is in the glass), the LED clock and the ruler, the prep sheet,
 * the stations, the suppliers on their rails and the printed map slip of where the food comes from (its frame, rings,
 * dots and leaders redrawn by hand; the coastline is data). It adds a live "on the pass now" marker on every docket
 * (Stockholm time against the seatings, `lib/rebar-rutabaga/kitchen-pass.ts`), a house story and a crow-flies
 * distance for every supplier, a drawn tool and a note for every station, and a caption on every picture. Sources:
 * `sources/kitchen.md`.
 *
 * Second pass (owner, 2026-12-17: "way more assets", "never a wall of text"): every section lies on toned background
 * pictures cut to clashing outlines (the grounds), pictures sit beside and inside the words, and cut-outs overlap
 * slip corners; every field of words is lined with a paper scan; the long passages break at their sentences into
 * separate blocks; and the words take a dozen forms (a ransom-note title, a path-set kicker, stamps, vertical labels,
 * outlined numerals, index cards, balloons, luggage tags, margin notes). Sixty-eight source pictures in all.
 *
 * Motion. At rest, CSS: dockets flap in a draught, produce tumbles along the rails, pictures bob and sway, the ticker
 * crawls, the signal lamp blinks. On scroll, CSS scroll-driven animations: the title's words come apart, pictures ride
 * four parallax depths, the ruler's fuse burns through the seating, the map slip swings in,
 * supplier rows slide from alternating sides; and the stepped print of each rail (armed by script, louder now). One
 * `useLiveLoop` per rail bends its bar by the scroll speed (full tier only); the grounds never move. The server renders the still composition and the pass board for the render time; the client keeps the
 * board current once a minute. Under Still nothing moves and nothing is hidden.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, RefObject } from 'react';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { PRODUCERS, fanAngles, producerPoint } from '@/lib/rebar-rutabaga/producers';
import type { Producer } from '@/lib/rebar-rutabaga/producers';
import { MAP_KM, MAP_UNITS, NEIGHBOUR_PATHS, SWEDEN_PATH } from '@/lib/rebar-rutabaga/sweden-outline';
import { clockText, type Ymd } from '@/lib/rebar-rutabaga/hours';
import { LEAVES_PASS_MIN, SEATING_MIN, crowKm, nextDocket, passBoard, type DocketState, type PassBoard } from '@/lib/rebar-rutabaga/kitchen-pass';
import { arrowPath, blobPath, boltPath, jitterPolygonCss, polygonCss, ribbonPath, rng, scribblePath, splatCss, splatPath, starburstCss, starburstPath, tapeCss, wobbleLine, type Pt } from '@/lib/rebar-rutabaga/organic';
import { balloonCss, groundQuad, groundStackPlace, groundTilt, tagCss, type GroundBox } from '@/lib/rebar-rutabaga/kitchen-shapes';
import { courseText, techniqueText } from './copy';
import { kitchenCaptions, stationTools, supplierStory, type KitchenPic, type ToolId } from './kitchen-copy';
import { RrLink } from './shared';
import { prefersReducedMotion } from './motion/prefers';
import { useLiveLoop, useMotionTier } from './motion/useLiveLoop';
import { BoilContext, useBoil, useBoilItem, useBoilWorker } from './motion/useBoil';

export { LEAVES_PASS_MIN, SEATING_MIN };

const TECHNIQUES = ['direct', 'reverse', 'frozen-reverse', 'fluid-gel', 'espuma', 'aerogel'] as const;

const clock = (min: number) => `${Math.floor(min / 60)}:${String(min % 60).padStart(2, '0')}`;

// ── shapes ───────────────────────────────────────────────────────────────

/** A field's torn outline, for a decorative child: links and focus rings in its sibling content are never clipped. */
function Field({ seed, tear = 2.4, className }: { seed: number; tear?: number; className?: string }) {
  return <span aria-hidden="true" className={`rk-field ${className ?? ''}`} style={{ clipPath: jitterPolygonCss({ seed, tear, perSide: 20 }) }} />;
}

/** A hand-drawn stroke through a list of points: each step a short wobbling run of straight steps. */
function scribble(pts: readonly Pt[], seed: number, amp = 1.1): string {
  let d = '';
  for (let i = 1; i < pts.length; i++) {
    const [x1, y1] = pts[i - 1]!;
    const [x2, y2] = pts[i]!;
    d += wobbleLine({ seed: seed + i * 7, x1, y1, x2, y2, amp, step: 2.5 });
  }
  return d;
}

/** Points round an oval, from `a0` to `a1` radians, as a polyline (the scribble makes it lumpy). */
function oval(cx: number, cy: number, rx: number, ry: number, n: number, a0 = 0, a1 = Math.PI * 2): Pt[] {
  return Array.from({ length: n + 1 }, (_, i) => {
    const a = a0 + ((a1 - a0) * i) / n;
    return [cx + Math.cos(a) * rx, cy + Math.sin(a) * ry] as const;
  });
}

/** The strokes of each station's tool, drawn in a 100 × 100 box. Real tools, drawn by the house. */
function toolStrokes(id: ToolId): Pt[][] {
  switch (id) {
    case 'bell':
      return [
        oval(50, 60, 27, 26, 18, Math.PI, Math.PI * 2),
        [[16, 60], [84, 60], [88, 72], [12, 72], [16, 60]],
        [[50, 34], [50, 24]],
        oval(50, 20, 6, 4, 10),
        [[24, 80], [30, 77]],
        [[76, 80], [70, 77]],
      ];
    case 'knife':
      return [
        [[6, 52], [22, 46], [62, 44], [64, 44], [64, 58], [34, 60], [14, 58], [6, 52]],
        [[64, 46], [94, 47], [97, 52], [94, 57], [64, 57]],
        [[71, 50], [75, 54]],
        [[75, 50], [71, 54]],
        [[82, 50], [86, 54]],
        [[86, 50], [82, 54]],
      ];
    case 'spoon':
      return [
        oval(28, 50, 22, 14, 20),
        [[17, 45], [26, 45]],
        [[17, 55], [26, 55]],
        [[30, 50], [40, 50]],
        [[50, 47], [96, 42], [97, 46], [50, 53]],
      ];
    case 'oyster':
      return [
        [[4, 50], [26, 42], [40, 45], [40, 55], [26, 58], [4, 50]],
        [[40, 36], [45, 36], [45, 64], [40, 64], [40, 36]],
        oval(68, 50, 23, 11, 18),
        [[56, 45], [80, 45]],
        [[56, 55], [80, 55]],
      ];
    case 'whisk':
      return [
        [[70, 45], [97, 46], [97, 54], [70, 55], [70, 45]],
        oval(39, 50, 32, 6, 16),
        oval(39, 50, 31, 12, 16),
        oval(39, 50, 30, 18, 16),
        oval(39, 50, 29, 24, 16),
      ];
    case 'spike':
      return [
        oval(50, 86, 30, 7, 16),
        [[50, 86], [50, 8]],
        [[28, 30], [70, 25], [73, 58], [31, 62], [28, 30]],
        [[35, 38], [62, 35]],
        [[35, 46], [65, 43]],
        [[35, 53], [55, 51]],
      ];
  }
}

function ToolDrawing({ id, seed }: { id: ToolId; seed: number }) {
  const strokes = useMemo(() => toolStrokes(id).map((s, k) => scribble(s, seed + k * 31)), [id, seed]);
  return (
    <svg className="rk-tool-svg" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
      <path className="rk-tool-blot" d={blobPath({ seed: seed + 3, cx: 50, cy: 50, r: 38, roughness: 0.28, spikes: 0.1 })} />
      {strokes.map((d, i) => (
        <path key={i} className="rk-tool-ink" d={d} />
      ))}
    </svg>
  );
}

// ── pictures ─────────────────────────────────────────────────────────────

const DIR = '/rebar-rutabaga/collage/kitchen';
/** Each picture: its two output widths, the height of the larger, and whether it is cut out (alpha). */
const PICS: Record<KitchenPic, { w: readonly [number, number]; h: number; cut: boolean }> = {
  heda: { w: [380, 760], h: 755, cut: false },
  lobster: { w: [410, 820], h: 516, cut: false },
  kalf: { w: [350, 700], h: 578, cut: false },
  asparagus: { w: [360, 720], h: 456, cut: true },
  turkeypie: { w: [380, 760], h: 466, cut: false },
  bluebell: { w: [280, 560], h: 855, cut: true },
  yesbay: { w: [450, 900], h: 369, cut: false },
  nordkyn: { w: [260, 520], h: 360, cut: false },
  labeler: { w: [260, 520], h: 636, cut: true },
  locomotive: { w: [320, 640], h: 405, cut: true },
  semaphore: { w: [280, 560], h: 595, cut: true },
  munkedal: { w: [450, 900], h: 329, cut: false },
  modelboard: { w: [400, 800], h: 633, cut: false },
  radish: { w: [260, 520], h: 1011, cut: true },
  eggplant: { w: [320, 640], h: 610, cut: true },
  tomato: { w: [320, 640], h: 442, cut: false },
  chou: { w: [280, 560], h: 419, cut: true },
  citron: { w: [340, 680], h: 450, cut: true },
  vendor: { w: [210, 420], h: 566, cut: true },
  cuneiform: { w: [240, 480], h: 458, cut: true },
};

/** A cut-out or blob-masked picture with its caption on a flat torn tag. The picture itself is decorative. */
function Pic({ name, seed, caption, className, sizes, eager = false }: { name: KitchenPic; seed: number; caption: string; className: string; sizes: string; eager?: boolean }) {
  const p = PICS[name];
  const mask = p.cut ? undefined : polygonCss({ seed, roughness: 0.24, spikes: 0.07 });
  return (
    <figure className={`rk-pic ${className}`}>
      <span className="rk-pic-move" aria-hidden="true">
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
          suppressHydrationWarning
        />
      </span>
      <figcaption className="rk-cap">
        <Field seed={seed + 900} tear={2.6} />
        <span>{caption}</span>
      </figcaption>
    </figure>
  );
}

// ── the second pass: three layers of picture, papers, shapes and text treatments ─────────────────────

/*
 * The owner, 2026-12-17: "way more assets ... add background images, add foreground images ... minimize areas with
 * just plain filled color". Every section now lies on toned background pictures (the grounds), each cut to a different
 * shape from its neighbour; pictures sit beside the text (middle); cut-outs overlap slip edges and seams (foreground,
 * never over a word). The pictures below are decorative: their sources are in CREDITS.md and sources/kitchen.md.
 */
const MORE = {
  'bg-market': { w: [720, 1440], h: 942, cut: false },
  'bg-centralmarket': { w: [600, 1200], h: 1118, cut: false },
  'bg-cotan': { w: [720, 1440], h: 1103, cut: false },
  'bg-fishfleet': { w: [600, 1200], h: 1141, cut: false },
  'bg-balaklava': { w: [720, 1440], h: 1117, cut: false },
  'bg-tokyotrain': { w: [600, 1200], h: 1225, cut: false },
  'bg-customhouse': { w: [720, 1440], h: 1360, cut: false },
  'bg-hucksters': { w: [720, 1440], h: 1112, cut: false },
  'bg-kitchenscene': { w: [720, 1440], h: 745, cut: false },
  'bg-breakfast': { w: [720, 1440], h: 928, cut: false },
  'bg-kitchensl': { w: [600, 1200], h: 988, cut: false },
  'bg-gotacanal': { w: [600, 1200], h: 1139, cut: false },
  'bg-sampler': { w: [600, 1200], h: 1398, cut: false },
  'bg-fishsl': { w: [720, 1440], h: 1141, cut: false },
  'bg-jupiter': { w: [600, 1200], h: 1380, cut: false },
  'bg-eggs': { w: [720, 1440], h: 1222, cut: false },
  basket: { w: [300, 600], h: 446, cut: false },
  mice: { w: [300, 600], h: 634, cut: false },
  turnip: { w: [300, 600], h: 622, cut: false },
  bigradish: { w: [300, 600], h: 690, cut: false },
  surimono: { w: [300, 600], h: 484, cut: false },
  watch: { w: [300, 600], h: 613, cut: false },
  walrus: { w: [300, 600], h: 678, cut: false },
  chieftain: { w: [300, 600], h: 675, cut: false },
  anchor: { w: [300, 600], h: 676, cut: false },
  national: { w: [300, 600], h: 688, cut: false },
  shell: { w: [300, 600], h: 439, cut: false },
  bass: { w: [300, 600], h: 352, cut: false },
  mayer: { w: [300, 600], h: 861, cut: false },
  earthrise: { w: [300, 600], h: 486, cut: false },
  saturn: { w: [300, 600], h: 601, cut: false },
  wineglass: { w: [300, 600], h: 1419, cut: false },
  trumpet: { w: [300, 600], h: 1332, cut: false },
  'cut-saucepan': { w: [180, 360], h: 473, cut: true },
  'cut-kettle': { w: [180, 360], h: 472, cut: true },
  'cut-spoon': { w: [180, 360], h: 516, cut: true },
  'cut-salt': { w: [180, 360], h: 240, cut: true },
  'cut-oysterplate': { w: [180, 360], h: 270, cut: true },
  'cut-oysterplate2': { w: [180, 360], h: 281, cut: true },
  'cut-nautilus': { w: [180, 360], h: 470, cut: true },
  'cut-wallclock': { w: [180, 360], h: 458, cut: true },
  'cut-tableclock': { w: [180, 360], h: 466, cut: true },
  'cut-scale': { w: [180, 360], h: 259, cut: true },
} as const satisfies Record<string, { w: readonly [number, number]; h: number; cut: boolean }>;
type Extra = keyof typeof MORE;
type AnyPic = KitchenPic | Extra;
const dims = (n: AnyPic) => (n in MORE ? MORE[n as Extra] : PICS[n as KitchenPic]);

/** A bare decorative picture at two widths. */
function Img({ name, sizes, eager = false, className, style }: { name: AnyPic; sizes: string; eager?: boolean; className?: string; style?: CSSProperties }) {
  const p = dims(name);
  return (
    <img
      className={className}
      src={`${DIR}/${name}-${p.w[0]}.webp`}
      srcSet={`${DIR}/${name}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${name}-${p.w[1]}.webp ${p.w[1]}w`}
      sizes={sizes}
      width={p.w[1]}
      height={p.h}
      alt=""
      loading={eager ? 'eager' : 'lazy'}
      decoding="async"
      style={style}
      suppressHydrationWarning
    />
  );
}

type GroundShape = 'torn' | 'blob' | 'star' | 'splat';
interface GroundSpec {
  name: Extra;
  /** Box in per cent of the section: inline start, block start, inline size, block size. */
  at: GroundBox;
  shape: GroundShape;
  seed: number;
  /** A large piece, thousands of pixels tall, torn finely and tilted less so a tilt opens no gap. */
  big?: boolean;
}

/**
 * A section's ground as four overlapping torn pieces of different sizes (owner, 2026-12-17: one full-bleed rectangle per
 * section stacked the page into strips). The positions come from a seed; the pictures are the section's own.
 */
const quad = (names: readonly [Extra, Extra, Extra, Extra], seed: number): GroundSpec[] =>
  groundQuad(seed).map((at, i) => ({ name: names[i]!, at, shape: 'torn', seed: seed + i, big: true }));

const groundClip = (g: GroundSpec) => {
  switch (g.shape) {
    case 'torn':
      // a big piece is thousands of pixels tall: a small tear in per cent is still a ragged edge
      return jitterPolygonCss({ seed: g.seed, tear: g.big ? 1.4 : 3.5, perSide: 24 });
    case 'blob':
      return polygonCss({ seed: g.seed, roughness: 0.2, spikes: 0.05 });
    case 'star':
      return starburstCss({ seed: g.seed, rays: 15, inner: 0.74, jitter: 0.12 });
    case 'splat':
      return splatCss({ seed: g.seed, fingers: 6 });
  }
};

/**
 * The grounds: large toned pictures under a section's slips, each cut to its own shape and tilted its own way, of
 * different sizes, hanging off either edge and overlapping one another and the top of the next section, so they read
 * as a collage and never as a stack of strips. They never move.
 */
function Grounds({ items, eager = false }: { items: readonly GroundSpec[]; eager?: boolean }) {
  return (
    <div className="rk-grounds" aria-hidden="true">
      {items.map((g, i) => {
        const ph = groundStackPlace(g.seed);
        return (
          <span
            key={`${g.name}-${i}`}
            className={`rk-ground rk-ground-${g.shape}`}
            style={
              {
                '--x': `${g.at[0]}%`,
                '--y': `${g.at[1]}%`,
                '--w': `${g.at[2]}%`,
                '--h': `${g.at[3]}%`,
                '--r': `${groundTilt(g.seed + 400, g.big ? 1.8 : 2.5, g.big ? 3.4 : 6)}deg`,
                '--cw': groundClip(g),
                // on a phone the grounds stack down the section, each of its own width, hung off the edge by its own
                // amount, tilted its own way and torn top and bottom into the next
                '--pw': `${ph.w}%`,
                '--px': `${ph.x}%`,
                '--pg': ph.grow,
                '--pr': `${ph.tilt}deg`,
                '--ct': jitterPolygonCss({ seed: g.seed + 50, tear: 2.4, perSide: 16 }),
              } as CSSProperties
            }
          >
            <Img name={g.name} sizes={g.big || i === 0 ? (eager ? '100vw' : '(max-width: 800px) 100vw, 55vw') : `(max-width: 800px) 100vw, ${Math.min(45, Math.round(g.at[2] * 0.75))}vw`} eager={eager && i < 2} />
          </span>
        );
      })}
    </div>
  );
}

/** A foreground cut-out laid over a slip's edge or a seam: decorative, never over a word, never takes a pointer. */
function Cut({ name, className }: { name: Extra; className: string }) {
  return (
    <span className={`rk-cut ${className}`} aria-hidden="true">
      <Img name={name} sizes="(max-width: 800px) 30vw, 180px" />
    </span>
  );
}

type DecoKind = 'star' | 'splat' | 'bolt' | 'ribbon' | 'scribble' | 'arrow';
function decoD(kind: DecoKind, seed: number): string {
  switch (kind) {
    case 'star':
      return starburstPath({ seed, cx: 50, cy: 50, r: 46, rays: 16, inner: 0.6 });
    case 'splat':
      return splatPath({ seed, cx: 50, cy: 50, r: 24, fingers: 7 });
    case 'bolt':
      return boltPath({ seed, x1: 10, y1: 14, x2: 90, y2: 86, w: 6, teeth: 5 });
    case 'ribbon':
      return ribbonPath({ seed, x1: 2, y1: 50, x2: 98, y2: 50, w: 20, amp: 9 });
    case 'scribble':
      return scribblePath({ seed, x: 6, y: 20, w: 88, h: 60, loops: 8 });
    case 'arrow':
      return arrowPath({ seed, x1: 8, y1: 76, x2: 92, y2: 24, w: 5 });
  }
}

/** A loose shape of colour: starburst, splat, bolt, ribbon, scribble or arrow. Decorative. */
function Deco({ kind, seed, className }: { kind: DecoKind; seed: number; className: string }) {
  const d = useMemo(() => decoD(kind, seed), [kind, seed]);
  return (
    <svg className={`rk-deco rk-deco-${kind} ${className}`} viewBox="0 0 100 100" aria-hidden="true" focusable="false">
      <path d={d} />
    </svg>
  );
}

const STRIP_SHAPES = ['blob', 'star', 'torn', 'splat'] as const;
/** A run of pictures between blocks of text, each in a different outline from the one beside it, with a shape between. */
function Strip({ items, seed, className = '' }: { items: readonly AnyPic[]; seed: number; className?: string }) {
  const kinds: readonly DecoKind[] = ['star', 'bolt', 'splat', 'ribbon', 'scribble'];
  return (
    <div className={`rk-strip ${className}`} aria-hidden="true">
      {items.map((n, i) => {
        const shape = STRIP_SHAPES[(seed + i) % STRIP_SHAPES.length]!;
        const clip = dims(n).cut
          ? undefined
          : shape === 'blob'
            ? polygonCss({ seed: seed + i, roughness: 0.22, spikes: 0.06 })
            : shape === 'star'
              ? starburstCss({ seed: seed + i, rays: 13, inner: 0.8, jitter: 0.1 })
              : shape === 'torn'
                ? jitterPolygonCss({ seed: seed + i, tear: 6, perSide: 16 })
                : splatCss({ seed: seed + i, fingers: 5 });
        return (
          <span key={`${n}-${i}`} className={`rk-strip-pic rk-strip-${i}`}>
            {i > 0 ? <Deco kind={kinds[(seed + i) % kinds.length]!} seed={seed * 7 + i} className="rk-strip-deco" /> : null}
            <Img name={n} sizes="(max-width: 800px) 42vw, 16vw" style={clip ? { clipPath: clip } : undefined} />
          </span>
        );
      })}
    </div>
  );
}

/** A torn strip of tape, holding a slip to the ground in place of a clip. */
function Tape({ seed, className = '' }: { seed: number; className?: string }) {
  return <span className={`rk-tape ${className}`} aria-hidden="true" style={{ clipPath: tapeCss({ seed }) }} />;
}

const midClip = (shape: 'blob' | 'star' | 'torn' | 'splat', seed: number) =>
  shape === 'blob'
    ? polygonCss({ seed, roughness: 0.22, spikes: 0.06 })
    : shape === 'star'
      ? starburstCss({ seed, rays: 12, inner: 0.82, jitter: 0.1 })
      : shape === 'torn'
        ? jitterPolygonCss({ seed, tear: 6, perSide: 16 })
        : splatCss({ seed, fingers: 5 });

/** A middle-layer picture placed beside the words: decorative, in a shape of its own unless it is a cut-out. */
function Mid({ name, shape, seed, className, sizes = '(max-width: 800px) 40vw, 18vw' }: { name: AnyPic; shape: 'blob' | 'star' | 'torn' | 'splat'; seed: number; className: string; sizes?: string }) {
  const p = dims(name);
  const clip = p.cut ? undefined : midClip(shape, seed);
  // Where the picture floats beside words, the words run round its outline (a cut-out wraps as its box: its alpha
  // would only shape the float once the file has loaded, and lazy pictures load late).
  const wrap = clip ?? 'none';
  return (
    <span
      className={`rk-mid ${className}`}
      aria-hidden="true"
      // a tilt and a size of its own, so a run of these down a narrow table never lines up into a column
      style={{ '--wrap': wrap, '--mr': `${groundTilt(seed + 77, 2, 7)}deg`, '--mk': Math.round((0.86 + rng(seed + 78)() * 0.3) * 100) / 100 } as CSSProperties}
    >
      <Img name={name} sizes={sizes} style={clip ? { clipPath: clip } : undefined} />
    </span>
  );
}

/** Words set along a wobbling line (an SVG textPath): selectable, read in order, translated. */
function PathText({ id, seed, text, className = '' }: { id: string; seed: number; text: string; className?: string }) {
  const d = useMemo(() => wobbleLine({ seed, x1: 6, y1: 46, x2: 594, y2: 46, amp: 13, step: 22 }), [seed]);
  return (
    <svg className={`rk-pathtext ${className}`} viewBox="0 0 600 80" focusable="false">
      <path id={id} d={d} className="rk-pathtext-line" />
      <text className="rk-pathtext-words">
        <textPath href={`#${id}`} startOffset="2%">
          {text}
        </textPath>
      </text>
    </svg>
  );
}

/** A passage broken at its sentences into fragments, each its own block: no wall of words, same words in the same order. */
const sentences = (s: string) => s.split(/(?<=[.!?。؟])\s+/).filter(Boolean);

// ── the rail bar: bends with the scroll ──────────────────────────────────

/** Scroll speed, px a second, smoothed; read by every rail's loop. Written by one passive listener in the page. */
const scrollFeel = { v: 0, y: 0, at: 0 };

function railD(seed: number, t: number, bend: number) {
  return wobbleLine({ seed, x1: 0, y1: 20, x2: 1000, y2: 20, amp: 5 + bend, step: 20, t });
}

function RailBar({ seed }: { seed: number }) {
  const ref = useRef<SVGSVGElement>(null);
  const boxRef = useRef<HTMLSpanElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const full = useRef(false);
  // Where the browser can, the page's boil worker draws the rail (motion/useBoil.ts) and the page only passes it the
  // scroll's bend; elsewhere the page redraws the SVG path.
  const boil = useBoil();
  const handle = useBoilItem(boil, boxRef, canvasRef, ref, (svg) => {
    const cs = getComputedStyle(svg);
    const px = parseFloat(cs.strokeWidth) || 0;
    const cap = cs.strokeLinecap;
    return {
      shape: { kind: 'line', seed, x1: 0, y1: 20, x2: 1000, y2: 20, amp: 5, step: 20, speed: 0.08 },
      view: [1000, 40],
      margin: 30,
      fill: 'none',
      fps: 24,
      stroke: { color: cs.stroke, px, cap: cap === 'round' || cap === 'square' ? cap : 'butt' },
    };
  });
  const tier = useLiveLoop(
    boil ? boxRef : ref,
    (sec) => {
      if (!full.current) return;
      const bend = Math.min(14, Math.abs(scrollFeel.v) / 160);
      if (handle.current) handle.current.bend(bend);
      else ref.current?.firstElementChild?.setAttribute('d', railD(seed, sec * 0.08, bend));
      // still bent by the scroll: every frame until it straightens; at rest the rail boils 24 times a second
      return bend > 0.05;
    },
    { onStill: () => ref.current?.firstElementChild?.setAttribute('d', railD(seed, 0, 0)), fps: boil ? undefined : 24, scroll: true },
  );
  full.current = tier === 'full';
  return (
    <>
      <svg ref={ref} className="rk-bar" viewBox="0 0 1000 40" preserveAspectRatio="none" aria-hidden="true" focusable="false">
        <path d={railD(seed, 0, 0)} />
      </svg>
      {boil ? (
        <span ref={boxRef} className="rk-bar rr-boil" aria-hidden="true">
          <canvas ref={canvasRef} />
        </span>
      ) : null}
    </>
  );
}

/** A piece of produce tumbling along a rail. Decorative; a cut-out on its own alpha. */
function Tumble({ name, i }: { name: KitchenPic; i: number }) {
  const p = PICS[name];
  return (
    <span className={`rk-tumble rk-tumble-${i}`} aria-hidden="true">
      <img src={`${DIR}/${name}-${p.w[0]}.webp`} width={p.w[0]} height={Math.round((p.h * p.w[0]) / p.w[1])} alt="" loading="lazy" decoding="async" suppressHydrationWarning />
    </span>
  );
}

// ── the live pass ────────────────────────────────────────────────────────

/** The current instant: the render time on the server, the reader's clock on the client, ticking once a minute. */
function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    setNow(new Date());
    const id = window.setInterval(() => setNow(new Date()), 30_000);
    return () => window.clearInterval(id);
  }, []);
  return now;
}

function useDayName(): (d: Ymd) => string {
  const { i18n } = useTranslation('c-rebar-rutabaga');
  return (d) =>
    new Intl.DateTimeFormat(i18n.language || 'en', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' }).format(new Date(Date.UTC(d.y, d.m - 1, d.d, 12)));
}

function docketLine(d: DocketState, t: TFunction, dayName: (d: Ymd) => string): string {
  switch (d.kind) {
    case 'pass':
      return t('kitchen.max.passNow', { ns: 'c-rebar-rutabaga', defaultValue: 'On the pass now. Leaves at {{time}}.', time: clockText(d.leaves) });
    case 'gone':
      return t('kitchen.max.passGone', { ns: 'c-rebar-rutabaga', defaultValue: 'Left the pass at {{time}}, {{n}} min ago.', time: clockText(d.left), n: d.ago });
    case 'due':
      return t('kitchen.max.passDue', { ns: 'c-rebar-rutabaga', defaultValue: 'Leaves the pass in {{n}} min, at {{time}}.', time: clockText(d.leaves), n: d.inMin });
    case 'later':
      if (d.today)
        return d.seating === 0
          ? t('kitchen.max.passTonight1', { ns: 'c-rebar-rutabaga', defaultValue: 'Tonight at {{time}}, first seating.', time: clockText(d.leaves) })
          : t('kitchen.max.passTonight2', { ns: 'c-rebar-rutabaga', defaultValue: 'Tonight at {{time}}, second seating.', time: clockText(d.leaves) });
      return t('kitchen.max.passNext', { ns: 'c-rebar-rutabaga', defaultValue: 'Next on the pass {{day}} at {{time}}.', day: dayName(d.day), time: clockText(d.leaves) });
  }
}

function boardLine(b: PassBoard, t: TFunction, dayName: (d: Ymd) => string): string {
  const time = clockText(b.now);
  const first = b.dockets[0]!;
  const at = first.kind === 'later' ? clockText(first.leaves) : '';
  if (!b.live && b.today) return t('kitchen.max.boardCold', { ns: 'c-rebar-rutabaga', defaultValue: 'Stockholm time {{time}}. The pass is cold. The next docket leaves at {{at}} tonight.', time, at });
  if (!b.live) return t('kitchen.max.boardClosed', { ns: 'c-rebar-rutabaga', defaultValue: 'Stockholm time {{time}}. The pass is cold until {{day}}. The first docket leaves at {{at}}.', time, at, day: dayName(b.day) });
  if (b.onPass !== null) return t('kitchen.max.boardPass', { ns: 'c-rebar-rutabaga', defaultValue: 'Stockholm time {{time}}. A seating is at the table, and No. {{no}} is on the pass now.', time, no: b.onPass + 1 });
  const n = nextDocket(b);
  if (n !== null) {
    const d = b.dockets[n]!;
    return t('kitchen.max.boardDue', { ns: 'c-rebar-rutabaga', defaultValue: 'Stockholm time {{time}}. A seating is at the table. No. {{no}} leaves the pass in {{n}} min.', time, no: n + 1, n: d.kind === 'due' ? d.inMin : 0 });
  }
  return t('kitchen.max.boardDone', { ns: 'c-rebar-rutabaga', defaultValue: 'Stockholm time {{time}}. Every docket of this seating has left the pass; the table is on its last course.', time });
}

// ── the head ─────────────────────────────────────────────────────────────

function Head({ board }: { board: PassBoard }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = kitchenCaptions(t);
  const dayName = useDayName();
  const title = t('kitchen.title', { defaultValue: 'Chemistry, timed to the minute.' });
  const words = title.split(' ');
  const crawl = (copy: number) => (
    <span className="rk-crawl-run" key={copy}>
      {COURSES.map((c, i) => (
        <span key={c.id} className="rk-crawl-item">
          <b>{t('kitchen.dktNo', { defaultValue: 'No. {{no}}', no: c.no })}</b> {courseText(c.id, t).name} <i>{clock(LEAVES_PASS_MIN[i]!)}</i>{' '}
          <span className="rk-crawl-mark">✂</span>{' '}
        </span>
      ))}
    </span>
  );
  return (
    <header className="rk-head">
      <Grounds
        eager
        items={[
          { name: 'bg-market', at: [-16, 0.5, 84, 96], shape: 'torn', seed: 101, big: true },
          { name: 'bg-cotan', at: [40, -3, 72, 64], shape: 'torn', seed: 102 },
          { name: 'bg-centralmarket', at: [30, 50, 80, 47.5], shape: 'torn', seed: 104 },
          { name: 'bg-fishfleet', at: [-10, 46, 52, 60], shape: 'star', seed: 103 },
        ]}
      />
      <div className="rk-collage rk-collage-head">
        <Pic name="heda" seed={11} caption={cap.heda} className="rk-p-heda rk-depth-2 rk-sway" eager sizes="(max-width: 800px) 40vw, 22vw" />
        <Pic name="lobster" seed={12} caption={cap.lobster} className="rk-p-lobster rk-depth-3 rk-bob" eager sizes="(max-width: 800px) 54vw, 26vw" />
        <Pic name="bluebell" seed={13} caption={cap.bluebell} className="rk-p-bluebell rk-depth-1 rk-roll" eager sizes="(max-width: 800px) 30vw, 13vw" />
        <Pic name="asparagus" seed={14} caption={cap.asparagus} className="rk-p-asparagus rk-depth-4 rk-bob" sizes="(max-width: 800px) 46vw, 22vw" />
        <Pic name="vendor" seed={15} caption={cap.vendor} className="rk-p-vendor rk-depth-2 rk-sway" sizes="(max-width: 800px) 26vw, 11vw" />
        <Pic name="cuneiform" seed={45} caption={cap.cuneiform} className="rk-p-cuneiform rk-depth-1 rk-bob" sizes="(max-width: 800px) 30vw, 13vw" />
        <Mid name="walrus" shape="star" seed={16} className="rk-m-walrus rk-depth-3" />
        <Mid name="surimono" shape="torn" seed={17} className="rk-m-surimono rk-depth-2" />
        <Deco kind="star" seed={18} className="rk-d-head1" />
        <Deco kind="bolt" seed={19} className="rk-d-head2" />
        <Deco kind="scribble" seed={20} className="rk-d-head3" />
      </div>

      <div className="rk-title-block">
        <p className="rk-kicker rk-kick-head">
          <Field seed={21} tear={7} />
          <span>{t('kitchen.kicker', { defaultValue: 'The kitchen' })}</span>
        </p>
        <h1 className="rk-title">
          <Field seed={22} tear={3} />
          <span className="rk-title-words" dir="auto">
            {words.map((w, i) => (
              <span key={i} className={`rk-word rk-w-${i % 6}`} style={{ '--i': i, '--rot': `${((i * 47) % 23) - 11}deg`, '--dx': `${((i * 37) % 13) - 6}` } as CSSProperties}>
                {w}
              </span>
            )).flatMap((el, i) => (i < words.length - 1 ? [el, ' '] : [el]))}
          </span>
        </h1>
        <Cut name="cut-kettle" className="rk-c-kettle" />
        <p className="rp-lede rk-lede">
          <Field seed={23} />
          <Tape seed={231} className="rk-tape-a" />
          <span>
            {t('kitchen.lede', {
              defaultValue:
                'Alginate, calcium, gellan, lecithin and liquid nitrogen, used on ingredients from people we can name. The technique is the same every night; the timing is what makes it dinner.',
            })}
          </span>
        </p>
        <div className="rk-board" role="status">
          <Field seed={24} tear={4} />
          <svg className="rk-lamp" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
            <path d={blobPath({ seed: 25, cx: 10, cy: 10, r: 6.4, roughness: 0.3, spikes: 0.12 })} />
          </svg>
          <p className="rk-board-kicker">{t('kitchen.max.boardKicker', { defaultValue: 'The pass, live' })}</p>
          <p className="rk-board-line" suppressHydrationWarning>
            {boardLine(board, t, dayName)}
          </p>
        </div>
        <Cut name="cut-saucepan" className="rk-c-saucepan" />
        <p className="rk-market">
          <span className="rk-field rk-tag" style={{ clipPath: tagCss({ seed: 26 }) }} aria-hidden="true" />
          <span>
            {t('kitchen.max.market', {
              defaultValue: 'Göteborg’s fish market hall, Feskekôrka, opened on 1 November 1874. Our cod still comes through the city’s fish auction.',
            })}
          </span>
        </p>
      </div>
      <div className="rk-crawl" aria-hidden="true">
        <Field seed={27} tear={9} />
        <div className="rk-crawl-track">
          {crawl(0)}
          {crawl(1)}
        </div>
      </div>
    </header>
  );
}

// ── the service: the clock, the ruler, three rails of dockets ────────────

const DOCKET_FIELDS = ['cream', 'pink', 'lemon', 'mint', 'tomato', 'sky', 'chartreuse', 'tangerine', 'shrimp'] as const;
/** The pictures between the rails, and their cut-outs at the dockets' corners. */
const STRIPS: readonly (readonly AnyPic[])[] = [
  ['anchor', 'cut-oysterplate', 'chieftain', 'earthrise'],
  ['saturn', 'national', 'cut-nautilus', 'shell'],
  ['trumpet', 'cut-tableclock', 'bass', 'basket'],
];
const DOCKET_PICS: readonly AnyPic[] = ['shell', 'mice', 'turnip', 'bass', 'watch', 'bigradish', 'surimono', 'saturn', 'national'];
const DOCKET_CUTS: readonly (Extra | null)[] = ['cut-salt', null, 'cut-spoon', null, 'cut-oysterplate2', null, 'cut-scale', null, 'cut-kettle'];
const TUMBLERS: readonly (readonly [KitchenPic, KitchenPic])[] = [
  ['citron', 'chou'],
  ['radish', 'asparagus'],
  ['chou', 'citron'],
];

function Service({ board }: { board: PassBoard }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = kitchenCaptions(t);
  const dayName = useDayName();
  const [active, setActive] = useState<number | null>(null);
  const shown = active === null ? SEATING_MIN : LEAVES_PASS_MIN[active]!;
  const on = (i: number | null) => ({
    onMouseEnter: () => setActive(i),
    onMouseLeave: () => setActive(null),
    onFocus: () => setActive(i),
    onBlur: () => setActive(null),
  });
  const ruler = useMemo(() => wobbleLine({ seed: 301, x1: 0, y1: 50, x2: 1000, y2: 50, amp: 6, step: 12 }), []);
  return (
    <section className="rk-service" aria-labelledby="rp-service">
      <Grounds
        items={[
          ...quad(['bg-balaklava', 'bg-gotacanal', 'bg-kitchenscene', 'bg-fishsl'], 201),
          { name: 'bg-tokyotrain', at: [58, -2, 46, 34], shape: 'splat', seed: 202 },
          { name: 'bg-customhouse', at: [-8, 30, 50, 40], shape: 'blob', seed: 203 },
          { name: 'bg-hucksters', at: [46, 62, 60, 40], shape: 'star', seed: 204 },
          { name: 'bg-sampler', at: [-6, 74, 44, 30], shape: 'splat', seed: 205 },
          { name: 'bg-eggs', at: [60, 30, 44, 30], shape: 'blob', seed: 206 },
        ]}
      />
      <div className="rk-collage rk-collage-service">
        <Pic name="semaphore" seed={31} caption={cap.semaphore} className="rk-p-semaphore rk-depth-3 rk-signal" sizes="(max-width: 800px) 34vw, 16vw" />
        <Pic name="modelboard" seed={32} caption={cap.modelboard} className="rk-p-modelboard rk-depth-1" sizes="(max-width: 800px) 60vw, 26vw" />
        <Pic name="munkedal" seed={33} caption={cap.munkedal} className="rk-p-munkedal rk-depth-2 rk-sway" sizes="(max-width: 800px) 80vw, 34vw" />
        <Mid name="mayer" shape="blob" seed={36} className="rk-m-mayer rk-depth-1" />
        <Mid name="watch" shape="splat" seed={37} className="rk-m-watch rk-depth-3" />
        <Deco kind="ribbon" seed={38} className="rk-d-svc1" />
        <Deco kind="splat" seed={39} className="rk-d-svc2" />
      </div>
      <div className="rk-service-head">
        <div className="rk-service-words">
          <Field seed={34} tear={2} />
          <p className="rk-kicker rk-kick-path">
            <PathText id="rk-path-seating" seed={341} text={t('kitchen.serviceKicker', { defaultValue: 'One seating' })} />
          </p>
          <h2 id="rp-service" className="rk-h2">
            {t('kitchen.serviceTitle', { defaultValue: 'Nine courses in two hours and fifty minutes.' })}
          </h2>
          <div className="rk-frags">
            {sentences(
              t('kitchen.serviceLede', {
                defaultValue:
                  'Each sphere holds for about four minutes, so the kitchen does not plate a course until the table before it is cleared. This is when each one leaves the pass, counted from the moment you sit down.',
              }),
            ).map((line, k) => (
              <p key={k} className={`rk-lede-s rk-frag rk-frag-${k % 3}`}>
                {line}
              </p>
            ))}
          </div>
          <Cut name="cut-wallclock" className="rk-c-wallclock" />
        </div>
        <p className="rk-led" aria-hidden="true">
          <Field seed={35} tear={5} />
          <Tape seed={351} className="rk-tape-b" />
          <span className="rk-led-digits">
            <bdi>{clock(shown)}</bdi>
          </span>
          <span className="rk-led-label">
            {active === null ? t('kitchen.ledSeating', { defaultValue: 'At the table' }) : t('kitchen.ledPass', { defaultValue: 'Leaves the pass' })}
          </span>
        </p>
      </div>

      <div className="rk-ruler" aria-hidden="true">
        <svg className="rk-ruler-line" viewBox="0 0 1000 100" preserveAspectRatio="none" focusable="false">
          <path d={ruler} />
        </svg>
        <span className="rk-fuse" />
        <span className="rk-ruler-end" style={{ insetInlineStart: 0 }}>
          0:00
        </span>
        <span className="rk-ruler-end" style={{ insetInlineEnd: 0 }}>
          {clock(SEATING_MIN)}
        </span>
        {COURSES.map((c, i) => (
          <span key={c.id} className="rk-tick" data-on={active === i ? 'true' : 'false'} style={{ insetInlineStart: `${(LEAVES_PASS_MIN[i]! / SEATING_MIN) * 100}%` }}>
            <svg viewBox="0 0 10 60" preserveAspectRatio="none" focusable="false">
              <path d={wobbleLine({ seed: 320 + i, x1: 5, y1: 0, x2: 5, y2: 60, amp: 1.6, step: 4 })} />
            </svg>
            <i>{c.no}</i>
          </span>
        ))}
      </div>
      {[0, 3, 6].map((from, r) => (
        <div className="rk-rail-wrap" key={from}>
        <div className="rk-rail" data-rail="">
          <RailBar seed={400 + r} />
          <Tumble name={TUMBLERS[r]![0]} i={r * 2} />
          <Tumble name={TUMBLERS[r]![1]} i={r * 2 + 1} />
          <div
            className="rk-rail-scroll"
            role="group"
            aria-label={t('kitchen.railLabel2', {
              defaultValue: 'Courses {{from}} to {{to}}',
              from: from + 1,
              to: from + 3,
            })}
          >
            <div className="rk-rail-track">
              <ol className="rk-dockets">
                {COURSES.slice(from, from + 3).map((c, k) => {
                  const i = from + k;
                  const text = courseText(c.id, t);
                  const d = board.dockets[i]!;
                  return (
                    <li key={c.id} className="rk-slot" style={{ '--i': k, '--flap': `${3.1 + ((i * 7) % 5) * 0.37}s`, '--tilt': `${((i * 7) % 5) - 2}deg` } as CSSProperties}>
                      <span className="rk-clip" aria-hidden="true">
                        <svg viewBox="0 0 60 26" focusable="false">
                          <path d={blobPath({ seed: 500 + i, cx: 30, cy: 13, r: 11, aspect: 2.4, roughness: 0.24, spikes: 0.12 })} />
                        </svg>
                      </span>
                      <article className={`rk-dkt rk-dkt-course rk-on-${DOCKET_FIELDS[i]}`} data-docket={c.id} data-on={active === i ? 'true' : 'false'}>
                        <Field seed={600 + i} tear={3.2} className="rk-paper" />
                        <header className="rk-dkt-head">
                          <span className="rk-dkt-no">{t('kitchen.dktNo', { defaultValue: 'No. {{no}}', no: c.no })}</span>
                          <span className="rk-dkt-time">
                            <span className="rk-dkt-small rk-vert">{t('kitchen.dktLeaves', { defaultValue: 'Leaves the pass' })}</span>
                            <b>
                              <bdi>{clock(LEAVES_PASS_MIN[i]!)}</bdi>
                            </b>
                          </span>
                        </header>
                        <h3 className="rk-dkt-name">
                          <RrLink to={`/rebar-rutabaga/menu/${c.id}`} {...on(i)}>
                            {text.name}
                          </RrLink>
                        </h3>
                        <p className="rk-dkt-spec rk-stamp">{techniqueText(c.technique, t).name}</p>
                        <dl className="rk-dkt-rows">
                          <div>
                            <dt>{t('kitchen.dktSize', { defaultValue: 'Size' })}</dt>
                            <dd>
                              <bdi>{c.diameterMm} mm</bdi>
                            </dd>
                          </div>
                          <div>
                            <dt>{t('kitchen.dktTemp', { defaultValue: 'Served at' })}</dt>
                            <dd>
                              <bdi>{c.tempC} °C</bdi>
                            </dd>
                          </div>
                          <div>
                            <dt>{t('kitchen.dktBath', { defaultValue: 'In the bath' })}</dt>
                            <dd>{c.bathSec > 0 ? <bdi>{c.bathSec} s</bdi> : t('kitchen.dktNoBath', { defaultValue: 'none' })}</dd>
                          </div>
                        </dl>
                        <Mid name={DOCKET_PICS[i]!} shape={(['blob', 'star', 'splat', 'torn'] as const)[i % 4]!} seed={640 + i} className={`rk-dkt-pic rk-dkt-pic-${i % 2}`} sizes="(max-width: 800px) 26vw, 96px" />
                        <p className="rk-dkt-pair">{text.pairing}</p>
                        <p className="rk-pass" data-pass={d.kind} suppressHydrationWarning>
                          {docketLine(d, t, dayName)}
                        </p>
                      </article>
                      {DOCKET_CUTS[i] ? <Cut name={DOCKET_CUTS[i]!} className={`rk-c-dkt rk-c-dkt-${i % 3}`} /> : null}
                    </li>
                  );
                })}
              </ol>
            </div>
          </div>
        </div>
        <Strip items={STRIPS[r]!} seed={60 + r * 3} className={`rk-strip-${r}`} />
        </div>
      ))}
    </section>
  );
}

// ── the prep sheet and the stations ──────────────────────────────────────

const PREP_PICS: readonly AnyPic[] = ['mice', 'turnip', 'bigradish', 'wineglass', 'cut-spoon', 'surimono'];
const PREP_CUTS: readonly Extra[] = ['cut-salt', 'cut-kettle', 'cut-scale', 'cut-nautilus', 'cut-oysterplate2', 'cut-wallclock'];

function PrepSheet() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <div className="rk-slot rk-slot-prep" style={{ '--i': 0, '--flap': '4.6s', '--tilt': '-1.2deg' } as CSSProperties}>
      <span className="rk-clip" aria-hidden="true">
        <svg viewBox="0 0 60 26" focusable="false">
          <path d={blobPath({ seed: 701, cx: 30, cy: 13, r: 11, aspect: 2.4, roughness: 0.24, spikes: 0.12 })} />
        </svg>
      </span>
      <Tape seed={703} className="rk-tape-c" />
      <article className="rk-dkt rk-dkt-prep rk-on-lemon" aria-labelledby="rp-tech">
        <Field seed={702} tear={1.6} className="rk-paper" />
        <header className="rk-dkt-head">
          <span className="rk-dkt-no">{t('kitchen.techKicker', { defaultValue: 'Hydrocolloids' })}</span>
          <span className="rk-dkt-small">{t('kitchen.prepStamp', { defaultValue: 'Prep sheet' })}</span>
        </header>
        <h2 id="rp-tech" className="rk-dkt-title">
          {t('kitchen.techTitle', { defaultValue: 'Six ways to give a liquid a skin.' })}
        </h2>
        <Strip items={['basket', 'cut-saucepan', 'turnip']} seed={77} className="rk-strip-in" />
        <div className="rk-prep">
          {TECHNIQUES.map((id, n) => {
            const tx = techniqueText(id, t);
            const used = COURSES.filter((c) => c.technique === id);
            return (
              <div key={id} className={`rk-prep-item rk-prep-${n % 3}`}>
                <span className="rk-card-bg" aria-hidden="true" />
                <span className="rk-numeral" aria-hidden="true">
                  {String(n + 1).padStart(2, '0')}
                </span>
                <h3>
                  <span aria-hidden="true">{String(n + 1).padStart(2, '0')}</span> {tx.name}
                </h3>
                <Mid name={PREP_PICS[n]!} shape={(['star', 'blob', 'splat', 'torn', 'blob', 'star'] as const)[n]!} seed={760 + n} className={`rk-prep-pic rk-prep-pic-${n % 2}`} sizes="(max-width: 800px) 42vw, 150px" />
                {sentences(tx.body).map((line, k) => (
                  <p key={k} className={k % 2 ? 'rk-prep-line rk-prep-alt' : 'rk-prep-line'}>
                    {line}
                  </p>
                ))}
                <Mid name={PREP_CUTS[n]!} shape="blob" seed={780 + n} className={`rk-prep-cut rk-prep-cut-${n % 2}`} sizes="(max-width: 800px) 26vw, 90px" />
                <p className="rk-prep-used">
                  {t('kitchen.techUsed', { defaultValue: 'On tonight’s menu:' })}{' '}
                  {used.map((c, k) => (
                    <span key={c.id}>
                      {k > 0 ? ', ' : ''}
                      <RrLink to={`/rebar-rutabaga/menu/${c.id}`}>{courseText(c.id, t).name}</RrLink>
                    </span>
                  ))}
                </p>
              </div>
            );
          })}
        </div>
      </article>
      <Cut name="cut-salt" className="rk-c-prep" />
    </div>
  );
}

const STATION_PICS: readonly AnyPic[] = ['cut-tableclock', 'watch', 'cut-saucepan', 'cut-oysterplate', 'basket', 'cut-scale'];

function Stations() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const tools = stationTools(t);
  const rows = [
    [t('kitchen.roleHead', { defaultValue: 'Head chef' }), '1', t('kitchen.roleHeadDuty', { defaultValue: 'Calls every course from the pass; tastes every bath at 16:00.' })],
    [t('kitchen.roleSous', { defaultValue: 'Sous chefs' }), '2', t('kitchen.roleSousDuty', { defaultValue: 'One on the hot line, one on the cold; they swap on Fridays.' })],
    [
      t('kitchen.roleBath', { defaultValue: 'Bath cooks' }),
      '2',
      t('kitchen.roleBathDuty', {
        defaultValue: 'Drop, time, rinse and plate every sphere; nobody else touches the bath.',
      }),
    ],
    [t('kitchen.roleGarde', { defaultValue: 'Garde-manger' }), '1', t('kitchen.roleGardeDuty', { defaultValue: 'Oysters, cures, the 400-day salt, and the koji room.' })],
    [t('kitchen.rolePastry', { defaultValue: 'Pastry' }), '1', t('kitchen.rolePastryDuty', { defaultValue: 'The cloudberry, the gravel, and Tuesday’s butter.' })],
    [
      t('kitchen.rolePass', { defaultValue: 'Pass and plates' }),
      '2',
      t('kitchen.rolePassDuty', {
        defaultValue: 'Warm the steel, wipe the rims, carry. Two hundred plates a seating.',
      }),
    ],
  ] as const;
  const toolCol = t('kitchen.max.colTool', { defaultValue: 'The tool' });
  return (
    <div className="rk-slot rk-slot-stations" style={{ '--i': 1, '--flap': '5.3s', '--tilt': '1.1deg' } as CSSProperties}>
      <span className="rk-clip" aria-hidden="true">
        <svg viewBox="0 0 60 26" focusable="false">
          <path d={blobPath({ seed: 711, cx: 30, cy: 13, r: 11, aspect: 2.4, roughness: 0.24, spikes: 0.12 })} />
        </svg>
      </span>
      <Tape seed={713} className="rk-tape-d" />
      <article className="rk-dkt rk-dkt-stations rk-on-mint" aria-labelledby="rp-brigade">
        <Field seed={712} tear={1.4} className="rk-paper" />
        <header className="rk-dkt-head">
          <span className="rk-dkt-no">{t('kitchen.brigadeKicker', { defaultValue: 'The brigade' })}</span>
          <span className="rk-dkt-small">{t('kitchen.stationsStamp', { defaultValue: 'Stations' })}</span>
        </header>
        <h2 id="rp-brigade" className="rk-dkt-title">
          {t('kitchen.brigadeTitle', { defaultValue: 'Nine cooks for twenty-two guests.' })}
        </h2>
        <p className="rk-dkt-lede">
          {t('kitchen.brigadeLede', {
            defaultValue: 'Most of the work happens before the doors open. The bath is made at 15:00, tasted at 16:00 and discarded after the second seating.',
          })}
        </p>
        <Strip items={['kalf', 'cut-wallclock', 'mice']} seed={71} className="rk-strip-in" />
        <table className="rk-dtable rk-dtable-stn" role="table">
          <caption>{t('kitchen.brigadeCaption', { defaultValue: 'Who cooks, and what they own' })}</caption>
          <thead>
            <tr>
              <th scope="col">{t('kitchen.colRole', { defaultValue: 'Station' })}</th>
              <th scope="col" className="rk-r">
                {t('kitchen.colCount', { defaultValue: 'Cooks' })}
              </th>
              <th scope="col">{t('kitchen.colDuty', { defaultValue: 'What they own' })}</th>
              <th scope="col">{toolCol}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(([role, n, duty], k) => {
              const tool = tools[k]!;
              return (
                <tr key={role} role="row">
                  <th scope="row">{role}</th>
                  <td className="rk-r" data-label={t('kitchen.colCount', { defaultValue: 'Cooks' })}>
                    {n}
                  </td>
                  <td className="rk-duty" data-label={t('kitchen.colDuty', { defaultValue: 'What they own' })}>
                    <Mid name={STATION_PICS[k]!} shape={(['splat', 'blob', 'star', 'torn', 'splat', 'blob'] as const)[k]!} seed={820 + k} className="rk-row-pic" sizes="96px" />
                    {duty}
                  </td>
                  <td className="rk-tool" data-tool={tool.id} data-label={toolCol}>
                    <ToolDrawing id={tool.id} seed={800 + k * 17} />
                    <span className="rk-tool-words rk-card">
                      <span className="rk-card-bg" aria-hidden="true" />
                      <b>{tool.name}</b> {tool.note}
                    </span>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </article>
    </div>
  );
}

// ── suppliers and the map slip ───────────────────────────────────────────

function producerText(id: Producer['id'], t: TFunction): { what: string; from: string } {
  switch (id) {
    case 'birch':
      return {
        what: t('kitchen.pBirch', { defaultValue: 'Birch sap' }),
        from: t('kitchen.pBirchFrom', { defaultValue: 'A stand of 140 trees, north of Alingsås' }),
      };
    case 'oyster':
      return {
        what: t('kitchen.pOyster', { defaultValue: 'Flat oysters' }),
        from: t('kitchen.pOysterFrom', { defaultValue: 'Hand-lifted, Bohuslän coast' }),
      };
    case 'swede':
      return {
        what: t('kitchen.pSwede', { defaultValue: 'Rutabaga' }),
        from: t('kitchen.pSwedeFrom', { defaultValue: 'One field outside Varberg' }),
      };
    case 'cod':
      return {
        what: t('kitchen.pCod', { defaultValue: 'Cod' }),
        from: t('kitchen.pCodFrom', { defaultValue: 'Line-caught Skagerrak, via the Göteborg auction' }),
      };
    case 'marrow':
      return {
        what: t('kitchen.pMarrow', { defaultValue: 'Marrow bones' }),
        from: t('kitchen.pMarrowFrom', { defaultValue: 'A butcher in Halland' }),
      };
    case 'lingon':
      return {
        what: t('kitchen.pLingon', { defaultValue: 'Lingonberries' }),
        from: t('kitchen.pLingonFrom', { defaultValue: 'Picked in Dalsland, September' }),
      };
    case 'reindeer':
      return {
        what: t('kitchen.pReindeer', { defaultValue: 'Reindeer' }),
        from: t('kitchen.pReindeerFrom', { defaultValue: 'A Sámi herding family near Sarek' }),
      };
    case 'cloud':
      return {
        what: t('kitchen.pCloud', { defaultValue: 'Cloudberries' }),
        from: t('kitchen.pCloudFrom', { defaultValue: 'One family in Norrbotten (location withheld)' }),
      };
    case 'rye':
      return {
        what: t('kitchen.pRye', { defaultValue: 'Rye' }),
        from: t('kitchen.pRyeFrom', { defaultValue: 'Stone-milled in Västergötland' }),
      };
    case 'beer':
      return {
        what: t('kitchen.pBeer', { defaultValue: 'Pilsner and malt' }),
        from: t('kitchen.pBeerFrom', { defaultValue: 'Bruket Bryggeri' }),
      };
    case 'coffee':
      return {
        what: t('kitchen.pCoffee', { defaultValue: 'Coffee' }),
        from: t('kitchen.pCoffeeFrom', { defaultValue: 'Kaffeverket, roasted Mondays' }),
      };
  }
}

const NEAR_KM = 200;
const LABEL_R = 70;
const r2 = (v: number) => Math.round(v * 100) / 100;

/** The map slip: Sweden on an azimuthal equidistant projection centred on the kitchen; distance from the centre is true. */
function MapSlip({ hot, onHot }: { hot: Producer['id'] | null; onHot: (id: Producer['id'] | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const near = PRODUCERS.filter((p) => p.km < NEAR_KM);
  const fan = fanAngles(near, 29);
  const lf = useLocaleFormat();
  const nf = (n: number) => lf.number(n);
  // The sea is a lumpy blot drawn wide enough that its deepest dent (about 13 per cent) still clears Sweden's
  // northern tip (285 of 300 units). The distance rings wobble by about 7 per cent: hand-drawn, still readable.
  const edge = useMemo(() => blobPath({ seed: 901, cx: 0, cy: 0, r: MAP_UNITS * 1.12, roughness: 0.06, spikes: 0.03, points: 240 }), []);
  const frame = useMemo(() => blobPath({ seed: 902, cx: 0, cy: 0, r: MAP_UNITS * 1.16, roughness: 0.075, spikes: 0.04, points: 240 }), []);
  const rings = useMemo(() => [100, 500, 1000].map((km, i) => blobPath({ seed: 910 + i, cx: 0, cy: 0, r: (km / MAP_KM) * MAP_UNITS, roughness: 0.04, spikes: 0.025, points: 160 })), []);
  const cross = useMemo(() => wobbleLine({ seed: 920, x1: -7, y1: 0, x2: 7, y2: 0, amp: 1 }) + wobbleLine({ seed: 921, x1: 0, y1: -7, x2: 0, y2: 7, amp: 1 }), []);
  return (
    <div className="rk-slot rk-slot-map" style={{ '--i': 0, '--flap': '6.1s', '--tilt': '-0.8deg' } as CSSProperties}>
      <span className="rk-clip" aria-hidden="true">
        <svg viewBox="0 0 60 26" focusable="false">
          <path d={blobPath({ seed: 721, cx: 30, cy: 13, r: 11, aspect: 2.4, roughness: 0.24, spikes: 0.12 })} />
        </svg>
      </span>
      <Cut name="cut-nautilus" className="rk-c-map" />
      <figure className="rk-dkt rk-dkt-map rk-on-sky">
        <Field seed={722} tear={2} className="rk-paper" />
        <header className="rk-dkt-head">
          <span className="rk-dkt-no">{t('kitchen.mapStamp', { defaultValue: 'Map slip' })}</span>
          <span className="rk-dkt-small">{t('kitchen.mapCentre', { defaultValue: 'Centred on Verkstadsgatan' })}</span>
        </header>
        <svg
          className="rk-map"
          viewBox={`${-MAP_UNITS * 1.3} ${-MAP_UNITS * 1.3} ${MAP_UNITS * 2.6} ${MAP_UNITS * 2.6}`}
          role="img"
          aria-label={t('kitchen.mapLabel', {
            defaultValue: 'Map of Sweden centred on the kitchen in Göteborg, with the eleven producers plotted at their distance from it. The table lists them.',
          })}
        >
          <defs>
            <clipPath id="rk-map-clip">
              <path d={edge} />
            </clipPath>
          </defs>
          <path d={frame} className="rk-map-frame" />
          <g clipPath="url(#rk-map-clip)">
            <image
              href={`${DIR}/bg-hucksters-720.webp`}
              x={-MAP_UNITS * 1.2}
              y={-MAP_UNITS * 1.2}
              width={MAP_UNITS * 2.4}
              height={MAP_UNITS * 2.4}
              preserveAspectRatio="xMidYMid slice"
              className="rk-map-picture"
            />
            <path d={edge} className="rk-map-sea" />
            {NEIGHBOUR_PATHS.map((d, i) => (
              <path key={i} d={d} className="rk-map-land2" />
            ))}
            <path d={SWEDEN_PATH} className="rk-map-land" />
          </g>
          <path d={edge} className="rk-map-edge" />
          {[100, 500, 1000].map((km, i) => (
            <g key={km}>
              <path d={rings[i]} className="rk-map-ring" />
              <text x={0} y={-(km / MAP_KM) * MAP_UNITS - 3} className="rk-map-ringlabel" textAnchor="middle">
                {t('kitchen.km', { defaultValue: '{{km}} km', km: nf(km) })}
              </text>
            </g>
          ))}
          <path d={cross} className="rk-map-cross" />
          {PRODUCERS.map((p, idx) => {
            const pt = producerPoint(p, MAP_KM, MAP_UNITS);
            const far = p.km >= NEAR_KM;
            const a = far ? (p.bearing * Math.PI) / 180 : (fan[p.id]! * Math.PI) / 180;
            const lx = r2(far ? pt.x + Math.sin(a) * 20 : Math.sin(a) * LABEL_R);
            const ly = r2(far ? pt.y - Math.cos(a) * 20 : -Math.cos(a) * LABEL_R);
            const n = idx + 1;
            return (
              <g key={p.id} className="rk-map-p" data-hot={hot === p.id ? 'true' : 'false'} onMouseEnter={() => onHot(p.id)} onMouseLeave={() => onHot(null)}>
                <path d={wobbleLine({ seed: 930 + idx, x1: pt.x, y1: pt.y, x2: lx, y2: ly, amp: 1.4, step: 3 })} className="rk-map-lead" />
                <path d={blobPath({ seed: 950 + idx, cx: pt.x, cy: pt.y, r: 3.2, roughness: 0.34, spikes: 0.22 })} className="rk-map-dot" />
                <path d={blobPath({ seed: 970 + idx, cx: lx, cy: ly, r: 10, roughness: 0.26, spikes: 0.1 })} className="rk-map-tag" />
                <text x={lx} y={ly + 4.6} textAnchor="middle" className="rk-map-no">
                  {n}
                </text>
              </g>
            );
          })}
        </svg>
        <figcaption className="rk-dkt-legend">
          {sentences(
            t('kitchen.mapLegend', {
              defaultValue:
                'Radius is distance, drawn linear: rings at 100, 500 and 1,000 km. Each dot sits at its distance in the table (by road) on the bearing to the named place. Cod (2 km) and coffee (4 km) sit under the cross at the centre. The cloudberry family’s location is withheld: its dot is at the middle of Norrbotten.',
            }),
          ).map((line, k) => (
            <p key={k} className={`rk-note rk-note-${k % 4}`}>
              <svg className="rk-note-arrow" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
                <path d={arrowPath({ seed: 740 + k, x1: 10, y1: 88, x2: 86, y2: 14, w: 6 })} />
              </svg>
              <span className="rk-note-words">{line}</span>
            </p>
          ))}
        </figcaption>
      </figure>
    </div>
  );
}

const SUPPLIER_PICS: readonly AnyPic[] = ['bigradish', 'cut-oysterplate2', 'turnip', 'bass', 'cut-spoon', 'mice', 'walrus', 'cut-salt', 'shell', 'basket', 'cut-kettle'];

function Suppliers({ hot, onHot }: { hot: Producer['id'] | null; onHot: (id: Producer['id'] | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const crowCol = t('kitchen.max.colCrow', { defaultValue: 'As the crow flies' });
  const storyLabel = t('kitchen.max.storyLabel', { defaultValue: 'House story' });
  return (
    <div className="rk-slot rk-slot-suppliers" style={{ '--i': 1, '--flap': '5.7s', '--tilt': '0.7deg' } as CSSProperties}>
      <span className="rk-clip" aria-hidden="true">
        <svg viewBox="0 0 60 26" focusable="false">
          <path d={blobPath({ seed: 731, cx: 30, cy: 13, r: 11, aspect: 2.4, roughness: 0.24, spikes: 0.12 })} />
        </svg>
      </span>
      <Tape seed={733} className="rk-tape-c" />
      <article className="rk-dkt rk-dkt-suppliers rk-on-shrimp" aria-labelledby="rp-producers">
        <Field seed={732} tear={1.2} className="rk-paper" />
        <header className="rk-dkt-head">
          <span className="rk-dkt-no">{t('kitchen.producersKicker', { defaultValue: 'Producers' })}</span>
          <span className="rk-dkt-small">{t('kitchen.suppliersStamp', { defaultValue: 'Suppliers' })}</span>
        </header>
        <h2 id="rp-producers" className="rk-dkt-title">
          {t('kitchen.producersTitle', { defaultValue: 'Eleven suppliers, and how far each one travels.' })}
        </h2>
        <p className="rk-dkt-lede">
          {t('kitchen.max.crowLede', {
            defaultValue:
              'The crow-flies figure is the great-circle distance from the kitchen to the place each supplier is named for. The house stories are the kitchen’s own.',
          })}
        </p>
        <Strip items={['yesbay', 'cut-oysterplate', 'earthrise']} seed={74} className="rk-strip-in" />
        <table className="rk-dtable rk-dtable-sup" role="table">
          <caption>
            {t('kitchen.producersCaption', {
              defaultValue: 'Distances are by road from Verkstadsgatan, rounded to five kilometres where they are more than ten.',
            })}
          </caption>
          <thead>
            <tr>
              <th scope="col" className="rk-r">
                {t('kitchen.colNo', { defaultValue: 'No.' })}
              </th>
              <th scope="col">{t('kitchen.colProduct', { defaultValue: 'What' })}</th>
              <th scope="col">{t('kitchen.colFrom', { defaultValue: 'From' })}</th>
              <th scope="col" className="rk-r">
                {t('kitchen.colKm', { defaultValue: 'Distance' })}
              </th>
              <th scope="col" className="rk-r">
                {crowCol}
              </th>
              <th scope="col" className="rk-r">
                {t('kitchen.colSince', { defaultValue: 'Since' })}
              </th>
            </tr>
          </thead>
          <tbody>
            {PRODUCERS.map((p, i) => {
              const tx = producerText(p.id, t);
              return (
                <tr key={p.id} role="row" style={{ '--row': i } as CSSProperties} data-hot={hot === p.id ? 'true' : 'false'} onMouseEnter={() => onHot(p.id)} onMouseLeave={() => onHot(null)}>
                  <td className="rk-r rk-no">{i + 1}</td>
                  <th scope="row">{tx.what}</th>
                  <td className="rk-from">
                    <Mid name={SUPPLIER_PICS[i % SUPPLIER_PICS.length]!} shape={(['blob', 'star', 'splat', 'torn'] as const)[i % 4]!} seed={1500 + i} className={`rk-row-pic rk-row-pic-${i % 2}`} sizes="96px" />
                    {tx.from}
                    <p className="rk-story" data-story={p.id}>
                      <span className="rk-balloon" style={{ clipPath: balloonCss({ seed: 1300 + i, tail: i % 2 ? 'end' : 'start' }) }} aria-hidden="true" />
                      <b>{storyLabel}</b> {supplierStory(p.id, t)}
                    </p>
                  </td>
                  <td className="rk-r rk-km">{t('kitchen.km', { defaultValue: '{{km}} km', km: p.km })}</td>
                  <td className="rk-r rk-crow" data-label={crowCol}>
                    <span className="rk-tagged">
                      <span className="rk-tag-shape" style={{ clipPath: tagCss({ seed: 1400 + i }) }} aria-hidden="true" />
                      <span className="rk-tag-words">{t('kitchen.km', { defaultValue: '{{km}} km', km: crowKm(p.id) })}</span>
                    </span>
                  </td>
                  <td className="rk-r rk-since" data-label={t('kitchen.colSince', { defaultValue: 'Since' })}>
                    {p.since}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </article>
    </div>
  );
}

// ── the page ─────────────────────────────────────────────────────────────

/** The stepped print: each rail, once it scrolls into view, prints its dockets one by one. Script-armed only. */
function useStepPrint(root: RefObject<HTMLElement | null>) {
  useEffect(() => {
    if (prefersReducedMotion() || typeof IntersectionObserver === 'undefined') return;
    const rails = Array.from(root.current?.querySelectorAll<HTMLElement>('[data-rail]') ?? []);
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          (e.target as HTMLElement).dataset.printed = 'true';
          io.unobserve(e.target);
        }
      },
      // A share of the rail would never be reached by a rail taller than the screen several times over (the prep
      // sheet on a phone): print once the rail's top has come an eighth of the way up the screen instead.
      { threshold: 0, rootMargin: '0px 0px -12% 0px' },
    );
    for (const r of rails) {
      // A rail already on screen prints at once; one below the fold waits for the reader.
      r.dataset.armed = 'true';
      io.observe(r);
    }
    return () => io.disconnect();
  }, [root]);
}

/** One passive listener: how fast the page is scrolling, for the rails to bend by. */
function useScrollFeel() {
  useEffect(() => {
    scrollFeel.y = window.scrollY;
    scrollFeel.at = performance.now();
    const on = () => {
      const now = performance.now();
      const dt = Math.max(16, now - scrollFeel.at);
      const v = ((window.scrollY - scrollFeel.y) / dt) * 1000;
      scrollFeel.v = scrollFeel.v * 0.7 + v * 0.3;
      scrollFeel.y = window.scrollY;
      scrollFeel.at = now;
    };
    const decay = window.setInterval(() => {
      if (performance.now() - scrollFeel.at > 120) scrollFeel.v *= 0.6;
    }, 120);
    window.addEventListener('scroll', on, { passive: true });
    return () => {
      window.removeEventListener('scroll', on);
      window.clearInterval(decay);
    };
  }, []);
}

export function KitchenPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = kitchenCaptions(t);
  const [hot, setHot] = useState<Producer['id'] | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const now = useNow();
  const board = useMemo(() => passBoard(now), [now]);
  useStepPrint(root);
  useScrollFeel();
  const boil = useBoilWorker(useMotionTier());

  return (
    <BoilContext.Provider value={boil}>
    <div className="rp-page rp-p-kitchen" ref={root}>
      <Head board={board} />

      <Service board={board} />

      <section className="rk-rails2" aria-label={t('kitchen.sheetsLabel', { defaultValue: 'Prep sheet and stations' })}>
        <Grounds
          items={[
            ...quad(['bg-kitchenscene', 'bg-hucksters', 'bg-balaklava', 'bg-sampler'], 1001),
            { name: 'bg-breakfast', at: [50, 8, 56, 34], shape: 'star', seed: 1002 },
            { name: 'bg-kitchensl', at: [-8, 40, 54, 30], shape: 'splat', seed: 1003 },
            { name: 'bg-jupiter', at: [40, 70, 66, 32], shape: 'blob', seed: 1004 },
            { name: 'bg-cotan', at: [-6, 74, 42, 28], shape: 'star', seed: 1005 },
            { name: 'bg-customhouse', at: [64, 38, 40, 30], shape: 'splat', seed: 1006 },
          ]}
        />
        <div className="rk-collage rk-collage-sheets">
          <Pic name="kalf" seed={41} caption={cap.kalf} className="rk-p-kalf rk-depth-2 rk-sway" sizes="(max-width: 800px) 50vw, 22vw" />
          <Pic name="turkeypie" seed={42} caption={cap.turkeypie} className="rk-p-turkeypie rk-depth-1" sizes="(max-width: 800px) 60vw, 26vw" />
          <Pic name="eggplant" seed={43} caption={cap.eggplant} className="rk-p-eggplant rk-depth-3 rk-spin" sizes="(max-width: 800px) 40vw, 18vw" />
          <Pic name="radish" seed={44} caption={cap.radish} className="rk-p-radish rk-depth-4 rk-sway" sizes="(max-width: 800px) 26vw, 12vw" />
          <Mid name="chieftain" shape="splat" seed={46} className="rk-m-chieftain rk-depth-2" />
          <Mid name="saturn" shape="blob" seed={47} className="rk-m-saturn rk-depth-3" />
          <Deco kind="arrow" seed={48} className="rk-d-sh1" />
          <Deco kind="star" seed={49} className="rk-d-sh2" />
        </div>
        <div className="rk-rail" data-rail="">
          <RailBar seed={410} />
          <Tumble name="chou" i={6} />
          <div className="rk-pair2">
            <PrepSheet />
            <Stations />
          </div>
        </div>
      </section>

      <section className="rk-rails3">
        <Grounds
          items={[
            ...quad(['bg-gotacanal', 'bg-kitchensl', 'bg-eggs', 'bg-jupiter'], 1101),
            { name: 'bg-sampler', at: [56, 6, 50, 36], shape: 'blob', seed: 1102 },
            { name: 'bg-fishsl', at: [-8, 46, 56, 34], shape: 'star', seed: 1103 },
            { name: 'bg-centralmarket', at: [44, 74, 62, 28], shape: 'splat', seed: 1104 },
            { name: 'bg-breakfast', at: [-6, 4, 40, 30], shape: 'splat', seed: 1105 },
            { name: 'bg-market', at: [60, 44, 44, 30], shape: 'star', seed: 1106 },
          ]}
        />
        <div className="rk-collage rk-collage-sup">
          <Pic name="yesbay" seed={51} caption={cap.yesbay} className="rk-p-yesbay rk-depth-2 rk-sway" sizes="(max-width: 800px) 70vw, 30vw" />
          <Pic name="nordkyn" seed={52} caption={cap.nordkyn} className="rk-p-nordkyn rk-depth-3 rk-bob" sizes="(max-width: 800px) 44vw, 18vw" />
          <Pic name="labeler" seed={53} caption={cap.labeler} className="rk-p-labeler rk-depth-1 rk-shake" sizes="(max-width: 800px) 34vw, 15vw" />
          <Pic name="tomato" seed={55} caption={cap.tomato} className="rk-p-tomato rk-depth-2 rk-bob" sizes="(max-width: 800px) 44vw, 20vw" />
          <Pic name="citron" seed={56} caption={cap.citron} className="rk-p-citron rk-depth-3 rk-sway" sizes="(max-width: 800px) 36vw, 16vw" />
          <Mid name="anchor" shape="star" seed={57} className="rk-m-anchor rk-depth-2" />
          <Mid name="national" shape="torn" seed={58} className="rk-m-national rk-depth-1" />
          <Deco kind="bolt" seed={59} className="rk-d-sup1" />
          <Deco kind="scribble" seed={60} className="rk-d-sup2" />
        </div>
        <div className="rk-rail" data-rail="">
          <RailBar seed={420} />
          <Tumble name="radish" i={7} />
          <div className="rk-pair3">
            <MapSlip hot={hot} onHot={setHot} />
            <Suppliers hot={hot} onHot={setHot} />
          </div>
        </div>
      </section>

      <footer className="rk-foot">
        <Grounds
          items={[
            { name: 'bg-eggs', at: [-14, 0.5, 74, 100], shape: 'torn', seed: 1201, big: true },
            { name: 'bg-kitchenscene', at: [36, 1, 78, 99], shape: 'torn', seed: 1204, big: true },
            { name: 'bg-hucksters', at: [60, 0, 44, 70], shape: 'star', seed: 1202 },
            { name: 'bg-tokyotrain', at: [-6, 30, 40, 74], shape: 'blob', seed: 1203 },
          ]}
        />
        <div className="rk-collage rk-collage-foot">
          <Pic name="locomotive" seed={54} caption={cap.locomotive} className="rk-p-locomotive rk-chug" sizes="(max-width: 800px) 46vw, 20vw" />
          <Mid name="earthrise" shape="splat" seed={61} className="rk-m-earthrise" />
          <Mid name="trumpet" shape="blob" seed={62} className="rk-m-trumpet" />
          <Deco kind="splat" seed={63} className="rk-d-foot1" />
        </div>
        <Cut name="cut-tableclock" className="rk-c-foot" />
        <p className="rk-closing">
          <Field seed={1210} tear={3} />
          <span>
            {t('kitchen.closingLine', {
              defaultValue: 'The bath is made at three. The doors open at quarter past five.',
            })}
          </span>
        </p>
        <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid rk-btn">
          <Field seed={1211} tear={8} className="rk-btn-field" />
          <span>{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
        </RrLink>
      </footer>
    </div>
    </BoilContext.Provider>
  );
}
