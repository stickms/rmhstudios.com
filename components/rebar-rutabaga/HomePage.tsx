/**
 * The front of the house, rebuilt as a cabinet of curiosities (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Home"). The world it collides: Victorian and older botanical plates of brassicas, NASA's planets and moons as the
 * nine spheres' cousins, Alfred Palmer's 1941 steelworks, Hokusai's wave, beetles, a lover's eye and an anatomist's
 * eyes, and a 1906 stereograph of Göteborg's market hall. Palette: acid chartreuse, hot vermilion, cobalt, bubblegum
 * pink, oxblood. Faces: Bungee Shade (the title's letters), Rubik Wet Paint (the section calls), Gloock (posters and
 * doors); reading text stays Alegreya.
 *
 * Everything the page had is still here: the live panorama (now seen through a torn hole), the premise, the readouts,
 * both calls to action, the caption, the nine spheres on the crane rail at true size (their outlines are lumpy blobs
 * around the measured diameter), the running sentence and its notes, the three doors and the call to the book. Added:
 * a cousin in the solar system for each sphere (ratios true to half a per cent, lib/rebar-rutabaga/home-almanac.ts),
 * a margin almanac computed for the render date, the rutabaga's history in Sweden, a footnote on every figure and a
 * catalogue of the pictures. Sources: components/rebar-rutabaga/sources/index.md.
 *
 * Motion. CSS: cut-outs orbit at rest, letters and slips wobble, a ticker crawls, six parallax depths and the title's
 * scatter run on scroll-driven animations (no main thread; a browser without them keeps the finished pose). JS, one
 * `useLiveLoop`: on the full tier the blob outlines boil (not mid-flick) and the hall's rim and the three doors stretch
 * with scroll speed. Still: nothing moves and nothing is hidden; server HTML is the still composition.
 *
 * The second pass (owner, 2026-12-17: "way more assets ... vary the way the text is shown ... fill all available
 * space"): a ground of toned pictures under every section (`Ground`, torn, never tiled, never moving), middle pictures
 * between the pieces of text (`Inset`), cut-outs pinned over slip corners (`.ix-fore`), shapes from every organic
 * family (`Shape`, `Tape`), a paper scan in every field and blob, and a dozen ways of setting words: a ticker of names,
 * a textPath on a wobbling arc, a date set on end, a rubber stamp, a speech balloon, a typed index card, a fragmented
 * column, text wrapped around a teapot (shape-outside), numerals filled with pictures, outlined numerals, luggage tags,
 * margin notes with hand-drawn arrows and a ransom note.
 *
 * Cost: one loop while the page is on screen; at most about twenty path rewrites a frame (only the visible ones) and
 * two custom properties on four elements when the scroll speed changes. Grounds are lazy below the scene and load at
 * 640 or 1280 by width. Measured in the hand-back of this redesign.
 */
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { TFunction } from 'i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { MENU_PRICE_SEK } from '@/lib/rebar-rutabaga/prices';
import { DOORS_MIN, SEATING_START_MIN, clockText, stockholmNow, type Ymd } from '@/lib/rebar-rutabaga/hours';
import { BODY_KM, COUSINS, daylightAt, moonAt, seasonAt, tonightAt, type Body } from '@/lib/rebar-rutabaga/home-almanac';
import { arrowPath, blobPath, boltPath, jitterPolygonCss, polygonCss, ribbonPath, rng, scribblePath, splatCss, starburstCss, tapeCss, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { courseText } from './copy';
import { RrLink, useKronor } from './shared';
import { useLiveLoop, useMotionTier } from './motion/useLiveLoop';
import { BoilContext, useBoil, useBoilItem, useBoilWorker } from './motion/useBoil';
import { boilMargin } from './motion/boil-geometry';

const Panorama = lazy(() => import('./Panorama').then((m) => ({ default: m.Panorama })));

/** One millimetre as a CSS pixel count (the 96 dpi reference pixel), so the spheres are drawn at the size they arrive. */
export const PX_PER_MM = 3.78;

const DIR = '/rebar-rutabaga/collage/index';

// ── pictures ──────────────────────────────────────────────────────────

interface Pic {
  name: string;
  /** Widths written by the recipe, smallest first; the last is the master. */
  widths: readonly number[];
  w: number;
  h: number;
  /** Already cut out (alpha): no mask needed. */
  cut?: boolean;
}

const PICS = {
  wave: { name: 'wave', widths: [640, 960, 1280], w: 1280, h: 959 },
  bessemer: { name: 'bessemer', widths: [400, 800], w: 800, h: 1013 },
  slag: { name: 'slag', widths: [320, 640], w: 640, h: 707 },
  navet: { name: 'navet-jaune', widths: [260], w: 260, h: 456, cut: true },
  eyeRing: { name: 'eye-miniature', widths: [200, 400], w: 400, h: 440, cut: true },
  eyePlate: { name: 'eye-plate', widths: [480, 960], w: 960, h: 350 },
  ladybird: { name: 'ladybird', widths: [240, 480], w: 480, h: 273, cut: true },
  stag: { name: 'stag-beetle', widths: [260, 520], w: 520, h: 604, cut: true },
  carved: { name: 'cabbage-beetle', widths: [260, 520], w: 520, h: 723, cut: true },
  section: { name: 'cabbage-section', widths: [360, 720], w: 720, h: 1113 },
  insects: { name: 'insects', widths: [480, 960], w: 960, h: 533 },
  market: { name: 'goteborg-market', widths: [320, 640], w: 640, h: 627 },
  screen: { name: 'four-seasons', widths: [480, 960], w: 960, h: 649 },
  nautilus: { name: 'nautilus', widths: [220, 440], w: 440, h: 599, cut: true },
  octopus: { name: 'octopus', widths: [320, 640], w: 640, h: 782 },
  crystal: { name: 'rock-crystal', widths: [180, 360], w: 360, h: 733, cut: true },
  // the second pass: grounds (large, toned, torn, never tiled), middle pictures and cut-outs
  gCelestial: { name: 'bg-celestial', widths: [640, 1280], w: 1280, h: 1492 },
  gBoats: { name: 'bg-boats', widths: [640, 1280], w: 1280, h: 988 },
  gLocomotion: { name: 'bg-locomotion', widths: [640, 1280], w: 1280, h: 692 },
  gTrains: { name: 'bg-trains', widths: [640, 1280], w: 1280, h: 644 },
  gLobsterpots: { name: 'bg-lobsterpots', widths: [640, 1280], w: 1280, h: 510 },
  gMushroomers: { name: 'bg-mushroomers', widths: [640, 1280], w: 1280, h: 459 },
  gSampler: { name: 'bg-sampler', widths: [640, 1280], w: 1280, h: 1524 },
  gInsects6: { name: 'bg-insects6', widths: [640, 1280], w: 1280, h: 823 },
  gAnatomy: { name: 'bg-anatomy', widths: [640, 1280], w: 1280, h: 1918 },
  gNeedlework: { name: 'bg-needlework', widths: [640, 1280], w: 1280, h: 1040 },
  gMarbled: { name: 'bg-marbled', widths: [640, 1280], w: 1280, h: 1707 },
  gLedger: { name: 'bg-ledger', widths: [640, 1280], w: 1280, h: 2027 },
  gCrab: { name: 'bg-crab', widths: [640, 1280], w: 1280, h: 1280 },
  gSaturn: { name: 'bg-saturn', widths: [640, 1280], w: 1280, h: 469 },
  seaweed: { name: 'seaweed', widths: [640, 1280], w: 1280, h: 1022 },
  plantspec: { name: 'plantspec', widths: [640, 1280], w: 1280, h: 1561 },
  bass: { name: 'bass', widths: [640, 1280], w: 1280, h: 852 },
  teapot: { name: 'teapot', widths: [180, 360], w: 360, h: 258, cut: true },
  candlestick: { name: 'candlestick', widths: [180, 360], w: 360, h: 540, cut: true },
  chair: { name: 'chair', widths: [180, 360], w: 360, h: 452, cut: true },
  scarab: { name: 'scarab', widths: [180, 360], w: 360, h: 313, cut: true },
  spoon: { name: 'spoon', widths: [180, 360], w: 360, h: 480, cut: true },
  hands: { name: 'hands', widths: [180, 360], w: 360, h: 246, cut: true },
  lobstercup: { name: 'lobstercup', widths: [180, 360], w: 360, h: 415 },
  dragonbowl: { name: 'dragonbowl', widths: [180, 360], w: 360, h: 206, cut: true },
  oysterplate: { name: 'oysterplate', widths: [180, 360], w: 360, h: 242, cut: true },
  mirror: { name: 'mirror', widths: [180, 360], w: 360, h: 450, cut: true },
  tortoise: { name: 'tortoise', widths: [180, 360], w: 360, h: 447, cut: true },
  doorkey: { name: 'doorkey', widths: [180, 360], w: 360, h: 1286, cut: true },
  shrike: { name: 'shrike', widths: [360, 720], w: 720, h: 873 },
  duck: { name: 'duck', widths: [360, 720], w: 720, h: 421 },
  deer: { name: 'deer', widths: [360, 720], w: 720, h: 443 },
  radish: { name: 'radish', widths: [360, 720], w: 720, h: 955 },
  mushrooms: { name: 'mushrooms', widths: [360, 720], w: 720, h: 987 },
  spacewalk: { name: 'spacewalk', widths: [360, 720], w: 720, h: 540 },
  watch: { name: 'watch', widths: [360, 720], w: 720, h: 592 },
  steelworker: { name: 'steelworker', widths: [360, 720], w: 720, h: 979 },
  wineglass: { name: 'wineglass', widths: [360, 720], w: 720, h: 1270 },
} as const satisfies Record<string, Pic>;

const BODY_PIC: Record<Body, string | null> = {
  Mimas: 'mimas',
  Pluto: 'pluto',
  Earth: 'earth',
  Moon: 'moon',
  Europa: 'europa',
  Io: 'io',
  Titan: 'titan',
  Enceladus: 'enceladus',
  Uranus: 'uranus',
  Triton: null,
  Charon: null,
  Jupiter: null,
};

const srcOf = (p: Pic, w: number) => `${DIR}/${p.name}${p.widths.length > 1 ? `-${w}` : ''}.webp`;

/**
 * Where a placed layer sits, as custom properties the CSS reads (`.ix-sp`): inline start, block start and width on
 * wide screens, with optional phone values. Percentages are of the section the layer belongs to.
 */
interface Place {
  x: string;
  y: string;
  w: string;
  h?: string;
  xm?: string;
  ym?: string;
  wm?: string;
  hm?: string;
  /** a tilt in degrees */
  r?: number;
  z?: number;
}

function placeStyle(p: Place): CSSProperties {
  const s: Record<string, string | number> = { '--x': p.x, '--y': p.y, '--w': p.w };
  if (p.h) s['--h'] = p.h;
  if (p.xm) s['--xm'] = p.xm;
  if (p.ym) s['--ym'] = p.ym;
  if (p.wm) s['--wm'] = p.wm;
  if (p.hm) s['--hm'] = p.hm;
  if (p.r !== undefined) s['--tilt'] = `${p.r}deg`;
  if (p.z !== undefined) s['--z'] = p.z;
  return s as CSSProperties;
}

const srcSetOf = (p: Pic) => (p.widths.length > 1 ? p.widths.map((w) => `${srcOf(p, w)} ${w}w`).join(', ') : undefined);

/** A decorative cut-out: a parallax layer, an orbit inside it, the picture masked by a blob unless it is a cut-out. */
function Cut({
  pic,
  className = '',
  seed,
  depth = 3,
  sizes,
  eager,
  rough = 0.16,
  place,
}: {
  pic: Pic;
  className?: string;
  seed: number;
  depth?: 1 | 2 | 3 | 4 | 5 | 6;
  sizes: string;
  eager?: boolean;
  rough?: number;
  place?: Place;
}) {
  const style: CSSProperties | undefined = pic.cut ? undefined : { clipPath: polygonCss({ seed, roughness: rough, spikes: 0.035 }) };
  return (
    <span className={`ix-cut ix-d${depth} ${place ? 'ix-sp ' : ''}${className}`} aria-hidden="true" style={place ? placeStyle(place) : undefined}>
      <span className="ix-orbit">
        <img
          src={srcOf(pic, pic.widths[0]!)}
          srcSet={srcSetOf(pic)}
          sizes={pic.widths.length > 1 ? sizes : undefined}
          width={pic.w}
          height={pic.h}
          alt=""
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          style={style}
          suppressHydrationWarning
        />
      </span>
    </span>
  );
}

/**
 * How a ground lies, from its seed, so no two grounds share a tilt or a sideways shift: a tilt on both widths (2 to
 * 3.6deg wide, 1.6 to 2.4deg on a phone, where the grounds stand thousands of pixels tall), and on a phone a width of
 * 128% to 148% hung off the two edges by unequal amounts, so the column of grounds never lines up on one left edge.
 * A ground the place already sets narrower than the column (a partial piece) keeps its phone width and shift.
 */
function groundLie(seed: number, p: Place): CSSProperties {
  const g = rng(seed * 7919 + 13);
  const sign = g() < 0.5 ? -1 : 1;
  const tilt = sign * (2 + g() * 1.6);
  const tiltM = -sign * (1.6 + g() * 0.8);
  const s: Record<string, string> = { '--gt': `${tilt.toFixed(2)}deg`, '--gtm': `${tiltM.toFixed(2)}deg` };
  const wm = parseFloat(p.wm ?? p.w);
  if (wm >= 100) {
    const w = Math.max(wm, 128 + g() * 20);
    const over = w - 100;
    s['--wm'] = `${w.toFixed(1)}%`;
    s['--xm'] = `${(-over * (0.25 + g() * 0.5)).toFixed(1)}%`;
  }
  return s as CSSProperties;
}

/**
 * A ground: a large toned picture under a section, torn at its edges and never tiled. It does not move per frame on
 * any tier (no parallax class), so it costs one decode and one paint.
 */
function Ground({ pic, seed, place, eager, sizes = '(min-width: 900px) 70vw, 120vw' }: { pic: Pic; seed: number; place: Place; eager?: boolean; sizes?: string }) {
  return (
    <span className="ix-ground ix-sp" aria-hidden="true" style={{ ...placeStyle(place), ...groundLie(seed, place), clipPath: jitterPolygonCss({ seed, tear: 5, perSide: 24 }) }}>
      <img
        src={srcOf(pic, pic.widths[0]!)}
        srcSet={srcSetOf(pic)}
        sizes={sizes}
        width={pic.w}
        height={pic.h}
        alt=""
        loading={eager ? 'eager' : 'lazy'}
        decoding="async"
        suppressHydrationWarning
      />
    </span>
  );
}

/** A middle picture in the flow, between two pieces of text, torn into a lump unless it is already cut out. */
function Inset({ pic, seed, className = '', sizes = '(min-width: 900px) 260px, 60vw', style }: { pic: Pic; seed: number; className?: string; sizes?: string; style?: CSSProperties }) {
  return (
    <span className={`ix-inset ${className}`} aria-hidden="true" style={style}>
      <img
        src={srcOf(pic, pic.widths[0]!)}
        srcSet={srcSetOf(pic)}
        sizes={sizes}
        width={pic.w}
        height={pic.h}
        alt=""
        loading="lazy"
        decoding="async"
        suppressHydrationWarning
        style={pic.cut ? undefined : { clipPath: polygonCss({ seed, roughness: 0.17, spikes: 0.04 }) }}
      />
    </span>
  );
}

type ShapeKind = 'star' | 'splat' | 'bolt' | 'ribbon' | 'scribble' | 'arrow';
type Ink = 'chart' | 'verm' | 'pink' | 'cobalt' | 'ox' | 'paper' | 'tang' | 'teal' | 'violet' | 'sky' | 'lilac' | 'deep';

/**
 * A shape from the organic families. The star and the splat are clipped boxes with a paper scan screened into their
 * colour (so they are never a flat field); the bolt, the ribbon, the scribble and the arrow are thin SVG paths.
 */
function Shape({ kind, seed, ink, place, className = '' }: { kind: ShapeKind; seed: number; ink: Ink; place: Place; className?: string }) {
  const cls = `ix-shape ix-sp ix-k-${ink} ix-sh-${kind} ${className}`;
  if (kind === 'star' || kind === 'splat') {
    const clip = kind === 'star' ? starburstCss({ seed, rays: 11 + (seed % 7), inner: 0.5 + (seed % 3) * 0.08 }) : splatCss({ seed, fingers: 6 + (seed % 4) });
    return <span className={cls} aria-hidden="true" style={{ ...placeStyle(place), clipPath: clip }} />;
  }
  let d: string;
  switch (kind) {
    case 'bolt':
      d = boltPath({ seed, x1: 50, y1: 2, x2: 50, y2: 98, w: 22, teeth: 4 });
      break;
    case 'ribbon':
      d = ribbonPath({ seed, x1: 2, y1: 50, x2: 98, y2: 50, w: 16, amp: 18 });
      break;
    case 'arrow':
      d = arrowPath({ seed, x1: 6, y1: 80, x2: 94, y2: 24, w: 7, head: 3 });
      break;
    default:
      d = scribblePath({ seed, x: 4, y: 8, w: 92, h: 84, loops: 7 });
  }
  return (
    <svg className={cls} viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false" style={placeStyle(place)}>
      <path d={d} />
    </svg>
  );
}

/** A strip of torn tape across a slip's edge. */
function Tape({ seed, ink, at = 's' }: { seed: number; ink: Ink; at?: 's' | 'e' | 'm' }) {
  return <span className={`ix-tape ix-tape-${at} ix-k-${ink}`} aria-hidden="true" style={{ clipPath: tapeCss({ seed }), rotate: `${((seed % 13) - 6) * 1.4}deg` }} />;
}

/** Steps along a straight edge with a little wander, so no edge of a hand-cut shape is ruled. */
function wander(r: () => number, from: [number, number], to: [number, number], n: number, amp: number): string[] {
  const out: string[] = [];
  for (let k = 0; k < n; k++) {
    const f = k / n;
    const x = from[0] + (to[0] - from[0]) * f + (k ? (r() - 0.5) * amp : 0);
    const y = from[1] + (to[1] - from[1]) * f + (k ? (r() - 0.5) * amp : 0);
    out.push(`${x.toFixed(1)}% ${y.toFixed(1)}%`);
  }
  return out;
}

/** A luggage tag: a torn box with a clipped point at the inline start. */
function tagCss(seed: number): string {
  const r = rng(seed);
  const pts = [
    ...wander(r, [16, 0], [100, 0], 10, 2.4),
    ...wander(r, [100, 0], [100, 100], 5, 2.4),
    ...wander(r, [100, 100], [16, 100], 10, 2.4),
    ...wander(r, [16, 100], [0, 50], 4, 2),
    ...wander(r, [0, 50], [16, 0], 4, 2),
  ];
  return `polygon(${pts.join(', ')})`;
}

/** A speech balloon's tail: a lumpy wedge. */
function tailCss(seed: number): string {
  const r = rng(seed);
  const pts = [...wander(r, [0, 0], [100, 0], 5, 4), ...wander(r, [100, 0], [12, 100], 7, 5), ...wander(r, [12, 100], [0, 0], 6, 4)];
  return `polygon(${pts.join(', ')})`;
}

/** A line of text set on a wobbling arc (an SVG textPath); the words themselves are given to readers by the caller. */
function Curved({ id, text, seed }: { id: string; text: string; seed: number }) {
  const d = useMemo(() => {
    const r = rng(seed);
    let s = 'M 8 92';
    for (let i = 1; i <= 96; i++) {
      const x = 8 + i * 6.2;
      const y = 92 - Math.sin((i / 96) * Math.PI) * 54 + Math.sin(i * 0.11) * 5 + (r() - 0.5) * 0.8;
      s += ` L ${x.toFixed(1)} ${y.toFixed(1)}`;
    }
    return s;
  }, [seed]);
  const size = Math.min(48, Math.round(1150 / Math.max(12, [...text].length)));
  return (
    <svg className="ix-curved" viewBox="0 0 612 112" aria-hidden="true" focusable="false">
      <path id={id} d={d} fill="none" />
      <text style={{ fontSize: size }}>
        <textPath href={`#${id}`} startOffset="50%" textAnchor="middle">
          {text}
        </textPath>
      </text>
    </svg>
  );
}

/** A rubber stamp's frame: four wobbling strokes, doubled. */
function StampFrame({ seed }: { seed: number }) {
  const d = useMemo(() => {
    const e = (k: number, a: [number, number], b: [number, number]) => wobbleLine({ seed: seed + k, x1: a[0], y1: a[1], x2: b[0], y2: b[1], amp: 0.9, step: 4 });
    return [e(1, [2, 3], [98, 2]), e(2, [98, 2], [97, 97]), e(3, [97, 97], [3, 98]), e(4, [3, 98], [2, 3]), e(5, [5, 7], [95, 6]), e(6, [95, 6], [94, 93]), e(7, [94, 93], [6, 94]), e(8, [6, 94], [5, 7])].join('');
  }, [seed]);
  return (
    <svg className="ix-stamp-frame" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path d={d} />
    </svg>
  );
}

/** Ransom-note words: each word cut from a different sheet. The sentence itself is given whole to readers. */
function Ransom({ text, seed }: { text: string; seed: number }) {
  const r = rng(seed);
  const words = text.split(/\s+/).filter(Boolean);
  return (
    <span className="ix-ransom" aria-hidden="true" dir="auto">
      {words.map((w, i) => (
        <span key={i} className={`ix-rw ix-rw${i % 6}`} style={{ rotate: `${((r() * 2 - 1) * 5).toFixed(1)}deg`, clipPath: jitterPolygonCss({ seed: seed + i, tear: 5, perSide: 15 }) }}>
          {w}
        </span>
      ))}
    </span>
  );
}

/** A flat colour field with a torn outline and a paper scan in it, for text to sit on. The clip is on a decorative child, never on a control. */
function Field({
  seed,
  tone,
  className = '',
  children,
  as: As = 'div',
  id,
  labelledBy,
  style,
  clip,
  paper,
}: {
  seed: number;
  tone: string;
  className?: string;
  children: ReactNode;
  as?: 'div' | 'section' | 'aside' | 'header' | 'li' | 'figure';
  id?: string;
  labelledBy?: string;
  style?: CSSProperties;
  clip?: string;
  paper?: 0 | 1 | 2 | 3;
}) {
  return (
    <As className={`ix-field ix-t-${tone} ix-pp${paper ?? seed % 4} ${className}`} id={id} aria-labelledby={labelledBy} style={style}>
      <span className="ix-field-bg" aria-hidden="true" style={{ clipPath: clip ?? jitterPolygonCss({ seed, tear: 2.2, perSide: 22 }) }} />
      {children}
    </As>
  );
}

/** A footnote mark: a superscript link with a 44px target from its pseudo-element. */
function Mark({ n }: { n: number }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <sup className="ix-mark">
      <a href={`#rp-note-${n}`} aria-label={t('home.noteLabel', { defaultValue: 'Note {{n}}', n })}>
        {n}
      </a>
    </sup>
  );
}

/** A hand-drawn underline under a standalone link (no straight rule anywhere). */
function Squiggle({ seed }: { seed: number }) {
  return (
    <svg className="ix-squiggle" viewBox="0 0 200 10" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path d={wobbleLine({ seed, x1: 2, y1: 5, x2: 198, y2: 5, amp: 3.2 })} />
    </svg>
  );
}

/** A torn edge in the previous section's colour, hanging over the top of this one, so no section starts on a straight line. */
function lipPolygon(seed: number): string {
  const r = rng(seed);
  const n = 40;
  const pts = ['0% 0%', '100% 0%'];
  for (let k = 0; k < n; k++) {
    const x = 100 - (k * 100) / (n - 1) + (k && k < n - 1 ? (r() - 0.5) * 1.6 : 0);
    const tongue = r() < 0.14 ? 22 + r() * 18 : 0;
    const y = Math.min(100, 30 + r() * 34 + tongue);
    pts.push(`${x.toFixed(1)}% ${y.toFixed(1)}%`);
  }
  return `polygon(${pts.join(', ')})`;
}

/** A section's torn top edge, in pixels so every section tears as deep whatever its height; the section rides up over
 * the one before it by the depth of the tear, so the seam between them is never a straight line. */
function tornTop(seed: number): string {
  const r = rng(seed);
  const n = 56;
  const pts: string[] = [];
  for (let k = 0; k < n; k++) {
    const x = (k * 100) / (n - 1) + (k && k < n - 1 ? (r() - 0.5) * 1.2 : 0);
    const tongue = r() < 0.12 ? 10 + r() * 14 : 0;
    pts.push(`${x.toFixed(1)}% ${Math.round(2 + r() * 26 + tongue)}px`);
  }
  pts.push('100% 100%', '0% 100%');
  return `polygon(${pts.join(', ')})`;
}

const LIP_TONE = { verm: 'var(--ix-verm)', cobalt: 'var(--ix-cobalt)', chart: 'var(--ix-chart)', ox: 'var(--ix-ox)', pink: 'var(--ix-pink)' } as const;

function Lip({ seed, tone }: { seed: number; tone: keyof typeof LIP_TONE }) {
  return <span className="ix-lip" aria-hidden="true" style={{ clipPath: lipPolygon(seed), '--lip': LIP_TONE[tone] } as CSSProperties} />;
}

// ── the morphing loop ─────────────────────────────────────────────────

interface Morph {
  el: SVGPathElement;
  /** the drawn element whose visibility decides whether the path boils (a clip path has no box of its own) */
  host: Element;
  seed: number;
  r: number;
  rough: number;
  spikes: number;
  speed: number;
}

/**
 * The page's one frame loop. Full tier: the registered blob paths boil (a slow `t`, 20 times a second) and the
 * stretchable layers on screen carry the scroll speed as `--ix-v` (-1..1) and `--ix-va` (0..1), which the CSS turns
 * into stretch. The speed is written on those few elements, never on the page root: a custom property on the root
 * re-resolves the style of every element below it, which measured at tens of milliseconds a frame on this page.
 * Lite: the loop runs but returns at once (the CSS drifts carry the page). Still: the loop never starts and the
 * paths keep their server shape.
 */
function useCabinetMotion(root: React.RefObject<HTMLDivElement | null>, offThread: boolean) {
  const morphs = useRef(new Map<string, Morph>());
  const visible = useRef(new Set<Element>());
  const stretchy = useRef(new Set<HTMLElement | SVGElement>());
  const state = useRef({ y: 0, v: 0, shown: 0, boilAt: -1, turn: 0 });
  const full = useRef(false);

  const register = useCallback((key: string, m: Omit<Morph, 'el' | 'host'>) => (el: SVGPathElement | null) => {
    if (el) morphs.current.set(key, { ...m, el, host: el.closest('svg') ?? el });
    else morphs.current.delete(key);
  }, []);

  const tier = useLiveLoop(
    root,
    (seconds, dt) => {
      if (!full.current) return;
      const s = state.current;
      // scroll speed, smoothed: px per second scaled so a brisk flick reads about 1
      const y = window.scrollY;
      const raw = dt > 0 ? (y - s.y) / dt / 2400 : 0;
      s.y = y;
      s.v += (Math.max(-1, Math.min(1, raw)) - s.v) * Math.min(1, dt * 6);
      if (Math.abs(s.v) < 0.004) s.v = 0;
      if (Math.abs(s.v - s.shown) > 0.02 || (s.v === 0 && s.shown !== 0)) {
        s.shown = s.v;
        const v = s.v.toFixed(2);
        const va = Math.abs(s.v).toFixed(2);
        for (const el of stretchy.current) {
          el.style.setProperty('--ix-v', v);
          el.style.setProperty('--ix-va', va);
        }
      }
      // While the stretch is still settling the loop runs every frame; at rest it wakes only to boil.
      const settling = s.v !== 0 || s.shown !== 0;
      // boil the visible outlines at 20 fps, and not while the page is moving fast (a rewritten clip path repaints
      // the picture inside it, and nobody watches a blob boil mid-flick). Two outlines per tick, taking turns: every
      // visible outline rewritten each tick cost about 1 s of a full scroll in the production build.
      if (seconds - s.boilAt < 0.75 / 20 && seconds >= s.boilAt) return settling;
      if (Math.abs(s.v) > 0.01) return settling;
      s.boilAt = seconds;
      const due = [...morphs.current.values()].filter((m) => visible.current.has(m.host));
      for (let i = 0; i < Math.min(2, due.length); i++) {
        const m = due[(s.turn + i) % due.length]!;
        m.el.setAttribute('d', blobPath({ seed: m.seed, cx: 50, cy: 50, r: m.r, roughness: m.rough, spikes: m.spikes, t: seconds * m.speed }));
      }
      s.turn = (s.turn + 2) % Math.max(1, due.length);
      return settling;
    },
    {
      onStill: () => {
        for (const el of stretchy.current) {
          el.style.removeProperty('--ix-v');
          el.style.removeProperty('--ix-va');
        }
      },
      // With the boil in a worker (motion/useBoil.ts) the loop has only the scroll stretch to carry, and sleeps at rest.
      fps: offThread ? undefined : 20,
      scroll: true,
    },
  );

  // Only what is on screen is rewritten: the outlines that boil and the layers that stretch.
  useEffect(() => {
    full.current = tier === 'full';
    const rootEl = root.current;
    if (tier !== 'full' || !rootEl) return;
    const shown = visible.current;
    const stretch = stretchy.current;
    const hosts = new Set<Element>([...morphs.current.values()].map((m) => m.host));
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const el = e.target as HTMLElement | SVGElement;
          if (hosts.has(el)) {
            if (e.isIntersecting) shown.add(el);
            else shown.delete(el);
          }
          if (!el.classList.contains('ix-stretch')) continue;
          if (e.isIntersecting) stretch.add(el);
          else {
            stretch.delete(el);
            el.style.removeProperty('--ix-v');
            el.style.removeProperty('--ix-va');
          }
        }
      },
      { rootMargin: '120px' },
    );
    for (const el of hosts) io.observe(el);
    for (const el of rootEl.querySelectorAll<HTMLElement | SVGElement>('.ix-stretch')) if (!hosts.has(el)) io.observe(el);
    return () => {
      io.disconnect();
      shown.clear();
      for (const el of stretch) {
        el.style.removeProperty('--ix-v');
        el.style.removeProperty('--ix-va');
      }
      stretch.clear();
    };
  }, [tier, root]);

  return { register, tier };
}

type Register = ReturnType<typeof useCabinetMotion>['register'];

const PAPERS = ['paper-blank', 'paper-sketch', 'paper-letter', 'paper-news'] as const;

/**
 * A blob drawn in a 100 × 100 box, registered to boil. The outline is a clip path over its colour and a paper scan
 * screened into that colour, so even the largest blob is never a flat field. `edge` draws the outline as a stroke too.
 */
function Blob({
  id,
  seed,
  r = 44,
  rough = 0.2,
  spikes = 0.04,
  speed = 0.05,
  className,
  register,
  edge,
  light,
}: {
  id: string;
  seed: number;
  r?: number;
  rough?: number;
  spikes?: number;
  speed?: number;
  className: string;
  register: Register;
  edge?: boolean;
  /** a pale fill: the light print is multiplied in, where the dark one screened in would wash it out to white */
  light?: boolean;
}) {
  const m = { seed, r, rough, spikes, speed };
  const d = blobPath({ seed, cx: 50, cy: 50, r, roughness: rough, spikes });
  const clip = `ix-clip-${id}`;
  const boil = useBoil();
  const svgRef = useRef<SVGSVGElement>(null);
  const boxRef = useRef<HTMLSpanElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  useBoilItem(boil, boxRef, canvasRef, svgRef, (svg) => {
    const fill = svg.querySelector('.ix-blob-fill');
    const img = svg.querySelector('image');
    const edge = svg.querySelector('.ix-blob-edge');
    if (!fill || !img) return null;
    const blend = getComputedStyle(img).mixBlendMode;
    const ecs = edge ? getComputedStyle(edge) : null;
    const px = ecs && ecs.stroke !== 'none' ? parseFloat(ecs.strokeWidth) || 0 : 0;
    return {
      shape: m,
      // the colour fills a box 5 units past the outline's own; only a stroked outline reaches further
      margin: px ? boilMargin(m, px) : 6,
      fill: getComputedStyle(fill).fill,
      paper: { url: new URL(img.getAttribute('href') ?? '', location.href).href, op: blend === 'screen' || blend === 'multiply' ? blend : 'source-over' },
      stroke: px && ecs ? { color: ecs.stroke, px } : undefined,
    };
  });
  return (
    <>
    <svg ref={svgRef} className={className} viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <defs>
        <clipPath id={clip}>
          <path ref={register(id, m)} d={d} />
        </clipPath>
      </defs>
      <g clipPath={`url(#${clip})`}>
        <path className="ix-blob-fill" d="M-5 -5 L105 -5 L105 105 L-5 105 Z" />
        <image className={`ix-blob-paper${light ? ' ix-blob-paper-light' : ''}`} href={`${DIR}/${PAPERS[seed % 4]}-${light ? 'light' : 'dark'}-480.webp`} x="0" y="0" width="100" height="100" preserveAspectRatio="none" />
      </g>
      {edge ? <path className="ix-blob-edge" ref={register(`${id}-edge`, m)} d={d} /> : null}
    </svg>
    {boil ? (
      <span ref={boxRef} className={`${className} rr-boil`} aria-hidden="true">
        <canvas ref={canvasRef} />
      </span>
    ) : null}
    </>
  );
}

/** A hanging course's sphere: a boiling body with a still shine, handed to the boil worker where it can be. */
function SphereSkin({ i, register }: { i: number; register: Register }) {
  const m = { seed: 900 + i, r: 50, rough: 0.16, spikes: 0.04, speed: 0.12 };
  const boil = useBoil();
  const svgRef = useRef<SVGSVGElement>(null);
  const boxRef = useRef<HTMLSpanElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const shine = blobPath({ seed: 950 + i, cx: 34, cy: 30, r: 11, roughness: 0.3, spikes: 0.05 });
  useBoilItem(boil, boxRef, canvasRef, svgRef, (svg) => {
    const body = svg.querySelector('.ix-sphere-body');
    const sh = svg.querySelector('.ix-sphere-shine');
    if (!body || !sh) return null;
    const bcs = getComputedStyle(body);
    const scs = getComputedStyle(sh);
    const px = bcs.stroke !== 'none' ? parseFloat(bcs.strokeWidth) || 0 : 0;
    return {
      shape: m,
      margin: boilMargin(m, px),
      fill: bcs.fill,
      stroke: px ? { color: bcs.stroke, px } : undefined,
      extras: [{ d: shine, fill: scs.fill, alpha: parseFloat(scs.opacity) || 1 }],
    };
  });
  return (
    <>
      <svg ref={svgRef} viewBox="0 0 100 100" focusable="false">
        <path className="ix-sphere-body" ref={register(`sphere-${i}`, m)} d={blobPath({ seed: m.seed, cx: 50, cy: 50, r: m.r, roughness: m.rough, spikes: m.spikes })} />
        <path className="ix-sphere-shine" d={shine} />
      </svg>
      {boil ? (
        <span ref={boxRef} className="rr-boil rr-boil-fill" aria-hidden="true">
          <canvas ref={canvasRef} />
        </span>
      ) : null}
    </>
  );
}

// ── the title ─────────────────────────────────────────────────────────

const TITLE = 'Rebar & Rutabaga';

/** The title's letters, each with its own scatter vector (seeded, so server and client agree). */
function Letters({ seed, className }: { seed: number; className: string }) {
  const r = rng(seed);
  const words = TITLE.split(' ');
  let i = 0;
  return (
    <span className={className} aria-hidden="true" dir="ltr">
      {words.map((w, wi) => (
        <span key={wi} className="ix-word">
          {[...w].map((ch) => {
            const k = i++;
            const style = {
              '--dx': `${Math.round((r() * 2 - 1) * 46)}vw`,
              '--dy': `${Math.round((r() * 2 - 1) * 60 + 10)}vh`,
              '--rot': `${Math.round((r() * 2 - 1) * 540)}deg`,
              '--sc': (0.4 + r() * 1.8).toFixed(2),
              '--wd': `${(-r() * 4).toFixed(2)}s`,
              '--tone': k % 4,
            } as CSSProperties;
            return (
              <span key={k} className={`ix-l ix-l${k % 4}`} style={style}>
                <span className="ix-l-in">{ch}</span>
              </span>
            );
          })}
        </span>
      ))}
    </span>
  );
}

// ── the scene ─────────────────────────────────────────────────────────

function Scene({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const host = useRef<HTMLElement>(null);
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  const hole = useMemo(() => polygonCss({ seed: 1963, roughness: 0.2, spikes: 0.05, points: 150 }), []);
  return (
    <section ref={host} className="rp-scene ix-scene" aria-labelledby="rp-hero-title">
      <Ground pic={PICS.gBoats} seed={1701} eager place={{ x: '-6%', y: '-3%', w: '60%', h: '74%', xm: '-10%', ym: '38%', wm: '120%', hm: '40%' }} />
      <Ground pic={PICS.plantspec} seed={1702} place={{ x: '-6%', y: '62%', w: '74%', h: '44%', xm: '-8%', ym: '74%', wm: '116%', hm: '30%' }} />
      <Blob id="scene-a" seed={41} rough={0.3} spikes={0.06} className="ix-bg ix-bg-scene-a" register={register} />
      <Blob id="scene-b" seed={77} rough={0.26} spikes={0.08} speed={0.08} className="ix-bg ix-bg-scene-b" register={register} />
      <Cut pic={PICS.wave} className="ix-c-wave" seed={11} depth={1} sizes="(min-width: 900px) 60vw, 120vw" eager rough={0.22} />
      <Cut pic={PICS.bessemer} className="ix-c-bessemer" seed={12} depth={4} sizes="(min-width: 900px) 22vw, 44vw" eager />

      <div className="ix-hole">
        <Blob id="rim" seed={1998} r={47} rough={0.22} spikes={0.07} speed={0.06} className="ix-rim ix-stretch" register={register} />
        <div className="rp-hall" style={{ clipPath: hole }}>
          <img
            className="rp-hall-still"
            src="/images/rebar-rutabaga/hall-1600.webp"
            width={1600}
            height={900}
            alt=""
            fetchPriority="high"
            decoding="async"
            suppressHydrationWarning
          />
          {mounted ? (
            <Suspense fallback={null}>
              <Panorama hostRef={host} />
            </Suspense>
          ) : null}
          <div className="rp-hall-pool" aria-hidden="true" />
        </div>
      </div>

      <Cut pic={PICS.navet} className="ix-c-navet" seed={13} depth={5} sizes="160px" eager />
      <Cut pic={PICS.eyeRing} className="ix-c-eye" seed={14} depth={6} sizes="140px" eager />
      <Cut pic={PICS.ladybird} className="ix-c-ladybird" seed={15} depth={3} sizes="180px" eager />
      <Cut pic={PICS.hands} seed={16} depth={4} sizes="160px" place={{ x: '44%', y: '70%', w: 'clamp(90px, 10vw, 150px)', xm: '62%', ym: '58%', r: -8, z: 2 }} />
      <Shape kind="star" seed={1703} ink="sky" place={{ x: '30%', y: '40%', w: 'clamp(90px, 11vw, 170px)', h: 'clamp(90px, 11vw, 170px)', xm: '70%', ym: '30%', z: 1 }} />
      <Shape kind="bolt" seed={1704} ink="violet" place={{ x: '2%', y: '30%', w: 'clamp(40px, 4vw, 64px)', h: 'clamp(140px, 22vw, 300px)', xm: '86%', ym: '64%' }} />

      <div className="rp-scene-text ix-scene-text">
        <Field seed={3} tone="chart" className="ix-kicker-field">
          <p className="rp-kicker ix-kicker">{t('home.kicker', { defaultValue: 'Göteborg · since 2021' })}</p>
        </Field>
        <Field seed={5} tone="cobalt" className="ix-title-field">
          <h1 className="rp-h1 ix-h1" id="rp-hero-title">
            <span className="ix-sr">
              <span>Rebar</span> <span className="rp-amp">&amp;</span> <span>Rutabaga</span>
            </span>
            <Letters seed={21} className="ix-letters ix-letters-hero" />
          </h1>
        </Field>
        <Field seed={7} tone="pink" className="ix-lede-field">
          <p className="rp-scene-lede ix-lede">
            {t('home.lede', {
              defaultValue:
                'Nine courses, every one of them a sphere, served on blackened steel in a rebar foundry that closed in 1998. Twenty-four bulbs at nine per cent. One candle per table.',
            })}
            <Mark n={8} />
            <Mark n={2} />
          </p>
        </Field>
      </div>

      <div className="rp-scene-foot ix-scene-foot">
        <ul className="rp-readouts ix-readouts">
          <li className="ix-chip ix-chip-a">
            <span className="ix-chip-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 101, roughness: 0.16, spikes: 0.04 }) }} />
            {t('hero.stars', { defaultValue: 'Two stars' })}
            <Mark n={5} />
          </li>
          <li className="ix-chip ix-chip-b">
            <span className="ix-chip-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 102, roughness: 0.16, spikes: 0.04 }) }} />
            {t('hero.nights', { defaultValue: 'Wed – Sat' })}
            <Mark n={6} />
          </li>
          <li className="ix-chip ix-chip-c ix-tag">
            <span className="ix-chip-bg ix-tag-bg" aria-hidden="true" style={{ clipPath: tagCss(103) }} />
            <span className="ix-tag-hole" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 107, roughness: 0.2, spikes: 0.05 }) }} />
            <bdi>{kr(MENU_PRICE_SEK)}</bdi>
            <Mark n={7} />
          </li>
        </ul>
        <div className="rp-scene-actions ix-actions">
          <Link to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid ix-btn">
            <span className="ix-btn-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 104, roughness: 0.15, spikes: 0.04 }) }} />
            <span className="ix-btn-label">{t('home.ctaBook', { defaultValue: 'Reserve a table' })}</span>
          </Link>
          <Link to="/rebar-rutabaga/menu" className="rp-textlink ix-link">
            {t('home.ctaMenu', { defaultValue: 'Read the menu' })}
            <Squiggle seed={105} />
          </Link>
        </div>
        <Field seed={9} tone="paper" className="ix-caption-field">
          <p className="rp-caption ix-caption">
            {t('home.hallCaption', {
              defaultValue: 'A fabrication hall with an overhead crane, standing in for ours. Ours has the same rail and fewer bulbs.',
            })}
          </p>
        </Field>
      </div>
    </section>
  );
}

// ── the ticker ────────────────────────────────────────────────────────

/** The rutabaga's names, as data: each word is the plant's own name in its own language, so it is never translated. */
const NAMES = [
  ['kålrot', 'sv'],
  ['rotabagge', 'sv'],
  ['rabba', 'sv'],
  ['kålroe', 'da'],
  ['lanttu', 'fi'],
  ['Steckrübe', 'de'],
  ['swede', 'en'],
  ['neep', 'sco'],
  ['navet jaune', 'fr'],
  ['rutabaga', 'en'],
] as const;

function Ticker() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const where = [
    t('home.max.tkSv', { defaultValue: 'Swedish and Norwegian' }),
    t('home.max.tkVg', { defaultValue: 'Västergötland' }),
    t('home.max.tkSk', { defaultValue: 'Skåne' }),
    t('home.max.tkDa', { defaultValue: 'Danish' }),
    t('home.max.tkFi', { defaultValue: 'Finnish' }),
    t('home.max.tkDe', { defaultValue: 'German' }),
    t('home.max.tkEn', { defaultValue: 'England' }),
    t('home.max.tkSco', { defaultValue: 'Scotland' }),
    t('home.max.tkQc', { defaultValue: 'Québec' }),
    t('home.max.tkUs', { defaultValue: 'America' }),
  ];
  const list = (hidden: boolean) => (
    <ul className="ix-ticker-run" aria-hidden={hidden || undefined}>
      {NAMES.map(([word, lang], i) => (
        <li key={word} className={`ix-tk ix-tk${i % 5}`}>
          <span className="ix-tk-word" lang={lang}>
            {word}
          </span>{' '}
          <span className="ix-tk-where">{where[i]}</span>
        </li>
      ))}
    </ul>
  );
  return (
    <div className="ix-ticker">
      <span className="ix-ticker-bg" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 31, tear: 9, perSide: 60 }) }} />
      <div className="ix-ticker-track">
        {list(false)}
        {list(true)}
      </div>
    </div>
  );
}

// ── the almanac ───────────────────────────────────────────────────────

function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    setNow(new Date());
    const id = window.setInterval(() => setNow(new Date()), 60_000);
    return () => window.clearInterval(id);
  }, []);
  return now;
}

function dayName(t: TFunction, lang: string, ymd: Ymd): string {
  const d = new Date(Date.UTC(ymd.y, ymd.m - 1, ymd.d, 12));
  try {
    return new Intl.DateTimeFormat(lang || 'en', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' }).format(d);
  } catch {
    return t('home.max.dateFallback', { defaultValue: '{{d}}/{{m}}', d: ymd.d, m: ymd.m });
  }
}

function TonightLine({ now }: { now: Date }) {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const night = tonightAt(now);
  const times = { d1: clockText(DOORS_MIN[0]), d2: clockText(DOORS_MIN[1]), s1: clockText(SEATING_START_MIN[0]), s2: clockText(SEATING_START_MIN[1]) };
  if (night.kind === 'service') {
    const head = t('home.max.tonightOpen', { defaultValue: 'Open tonight. Doors at {{d1}} and {{d2}}, seatings at {{s1}} and {{s2}}.', ...times });
    let phase: string;
    switch (night.phase) {
      case 'before':
        phase = t('home.max.phaseBefore', { defaultValue: 'The candles are not lit yet.' });
        break;
      case 'doors-first':
        phase = t('home.max.phaseDoors1', { defaultValue: 'The doors are open for the first seating.' });
        break;
      case 'first':
        phase = t('home.max.phaseFirst', { defaultValue: 'The first seating is at the table.' });
        break;
      case 'doors-second':
        phase = t('home.max.phaseDoors2', { defaultValue: 'The doors are open for the second seating.' });
        break;
      case 'second':
        phase = t('home.max.phaseSecond', { defaultValue: 'The second seating is at the table.' });
        break;
      default:
        phase = t('home.max.phaseDone', { defaultValue: 'Both seatings are done. The candles are out.' });
    }
    return (
      <p suppressHydrationWarning>
        <span className="ix-glyph" aria-hidden="true" suppressHydrationWarning>
          ◆{' '}
        </span>
        {head} {phase}
      </p>
    );
  }
  const next = dayName(t, i18n.language, night.next);
  let why: string;
  if (night.kind === 'private') why = t('home.max.closedPrivate', { defaultValue: 'Tuesday. The hall is booked for private dining.' });
  else if (night.reason === 'winter') why = t('home.max.closedWinter', { defaultValue: 'Shut for the winter break, 22 December to 7 January.' });
  else if (night.reason === 'july') why = t('home.max.closedJuly', { defaultValue: 'Shut for July.' });
  else if (night.reason === 'midsummer') why = t('home.max.closedMidsummer', { defaultValue: 'Shut for the week of midsummer.' });
  else why = t('home.max.closedWeekday', { defaultValue: 'Closed tonight. Sunday and Monday the hall is dark.' });
  return (
    <p suppressHydrationWarning>
      <span className="ix-glyph" aria-hidden="true" suppressHydrationWarning>
        ◇{' '}
      </span>
      {why} {t('home.max.nextDoors', { defaultValue: 'Next doors on {{next}} at {{d1}}.', next, d1: times.d1 })}
    </p>
  );
}

function Almanac({ register }: { register: Register }) {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const now = useNow();
  const season = seasonAt(now);
  const day = daylightAt(now);
  const moon = moonAt(now);
  const seasonName = (() => {
    switch (season.season) {
      case 'spring':
        return t('home.max.spring', { defaultValue: 'Spring' });
      case 'summer':
        return t('home.max.summer', { defaultValue: 'Summer' });
      case 'autumn':
        return t('home.max.autumn', { defaultValue: 'Autumn' });
      default:
        return t('home.max.winter', { defaultValue: 'Winter' });
    }
  })();
  const nextName = (() => {
    switch (season.next) {
      case 'march-equinox':
        return t('home.max.marchEquinox', { defaultValue: 'the March equinox' });
      case 'june-solstice':
        return t('home.max.juneSolstice', { defaultValue: 'the June solstice' });
      case 'september-equinox':
        return t('home.max.septemberEquinox', { defaultValue: 'the September equinox' });
      default:
        return t('home.max.decemberSolstice', { defaultValue: 'the December solstice' });
    }
  })();
  const moonName = (() => {
    switch (moon.phase) {
      case 'new':
        return t('home.max.moonNew', { defaultValue: 'new' });
      case 'waxing-crescent':
        return t('home.max.moonWaxCres', { defaultValue: 'a waxing crescent' });
      case 'first-quarter':
        return t('home.max.moonFirst', { defaultValue: 'at first quarter' });
      case 'waxing-gibbous':
        return t('home.max.moonWaxGib', { defaultValue: 'waxing gibbous' });
      case 'full':
        return t('home.max.moonFull', { defaultValue: 'full' });
      case 'waning-gibbous':
        return t('home.max.moonWanGib', { defaultValue: 'waning gibbous' });
      case 'last-quarter':
        return t('home.max.moonLast', { defaultValue: 'at last quarter' });
      default:
        return t('home.max.moonWanCres', { defaultValue: 'a waning crescent' });
    }
  })();
  const hours = Math.floor(day.minutes / 60);
  const mins = day.minutes % 60;
  const change = day.change;
  const history = [
    ['1578', t('home.max.hist1578', { defaultValue: 'A Swedish text describes "Hwit Kåål root", a white cabbage root.' })],
    ['1620', t('home.max.hist1620', { defaultValue: 'The Swiss botanist Gaspard Bauhin prints the first known description, of the plant growing wild in Sweden.' })],
    ['1750', t('home.max.hist1750', { defaultValue: 'Around this year, by John Sinclair’s account, it reaches England from Germany, where it is called the Swedish turnip.' })],
    ['1781', t('home.max.hist1781', { defaultValue: 'It reaches Scotland by way of Sweden, and becomes the neep.' })],
    ['1789', t('home.max.hist1789', { defaultValue: 'The first known use of "rutabaga" in English, from rotabagge, its name in Västergötland, the province around old Göteborg.' })],
    ['1916', t('home.max.hist1916', { defaultValue: 'Germany’s Steckrübenwinter of 1916 to 1917. Under the Allied blockade, rutabaga stew is the staple.' })],
  ] as const;
  return (
    <aside className="ix-almanac" aria-labelledby="ix-almanac-title">
      <Ground pic={PICS.gSampler} seed={1711} sizes="(min-width: 900px) 50vw, 120vw" place={{ x: '-12%', y: '-2%', w: '124%', h: '56%', xm: '-6%', ym: '0%', wm: '112%', hm: '54%' }} />
      <Ground pic={PICS.gTrains} seed={1712} place={{ x: '-20%', y: '50%', w: '130%', h: '54%', xm: '-10%', ym: '50%', wm: '120%', hm: '54%' }} />
      <Blob id="almanac" seed={505} rough={0.24} spikes={0.05} className="ix-bg ix-bg-almanac" register={register} />
      <Shape kind="splat" seed={1713} ink="tang" place={{ x: '56%', y: '30%', w: '52%', h: '22%', xm: '50%', ym: '28%', wm: '60%', hm: '14%' }} />
      <Shape kind="ribbon" seed={1714} ink="lilac" place={{ x: '-6%', y: '45%', w: '110%', h: '7%' }} />
      <Field seed={51} tone="chart" className="ix-alm-head">
        <h2 id="ix-almanac-title" className="ix-wet">
          {t('home.max.almanacTitle', { defaultValue: 'The almanac in the margin' })}
        </h2>
        <p className="ix-alm-date ix-vertical" suppressHydrationWarning>
          {dayName(t, i18n.language, stockholmNow(now))}
        </p>
      </Field>
      <Field seed={52} tone="paper" className="ix-alm-slip ix-slip-a ix-stamp-slip">
        <Tape seed={521} ink="sky" at="m" />
        <h3>{t('home.max.tonightTitle', { defaultValue: 'Tonight' })}</h3>
        <div className="ix-stamp">
          <StampFrame seed={522} />
          <TonightLine now={now} />
        </div>
      </Field>
      <Inset pic={PICS.mushrooms} seed={530} className="ix-in-mush" sizes="(min-width: 900px) 180px, 40vw" />
      <Field seed={53} tone="pink" className="ix-alm-slip ix-slip-b">
        <Cut pic={PICS.scarab} className="ix-fore ix-fore-tr" seed={531} depth={6} sizes="100px" />
        <h3>{t('home.max.seasonTitle', { defaultValue: 'The season' })}</h3>
        <p suppressHydrationWarning>
          {season.daysToNext === 0
            ? t('home.max.seasonToday', { defaultValue: '{{season}}, and {{next}} falls today.', season: seasonName, next: nextName })
            : t('home.max.seasonLine', { defaultValue: '{{season}}, {{days}} days to {{next}}.', season: seasonName, days: season.daysToNext, next: nextName })}
          <Mark n={19} />
        </p>
      </Field>
      <Inset pic={PICS.watch} seed={532} className="ix-in-watch" sizes="(min-width: 900px) 200px, 46vw" />
      <Field seed={54} tone="cobalt" className="ix-alm-slip ix-slip-c">
        <Tape seed={541} ink="tang" at="e" />
        <h3>{t('home.max.daylightTitle', { defaultValue: 'Daylight in Göteborg' })}</h3>
        <p suppressHydrationWarning>
          {t('home.max.daylightLine', { defaultValue: '{{h}} h {{m}} min of daylight today.', h: hours, m: mins })}{' '}
          {change > 0
            ? t('home.max.daylightMore', { defaultValue: '{{n}} min more than yesterday.', n: change })
            : change < 0
              ? t('home.max.daylightLess', { defaultValue: '{{n}} min less than yesterday.', n: -change })
              : t('home.max.daylightSame', { defaultValue: 'The same as yesterday, to the minute.' })}
          <Mark n={20} />
        </p>
      </Field>
      <Field seed={55} tone="sky" className="ix-alm-slip ix-slip-d ix-balloon" clip={polygonCss({ seed: 55, roughness: 0.12, spikes: 0.03 })}>
        <span className="ix-tail" aria-hidden="true" style={{ clipPath: tailCss(556) }} />
        <h3>{t('home.max.moonTitle', { defaultValue: 'The Moon' })}</h3>
        <p suppressHydrationWarning>
          {t('home.max.moonLine', { defaultValue: 'About {{lit}} per cent lit, {{phase}}. It is the rutabaga’s cousin, below.', lit: moon.lit, phase: moonName })}
          <Mark n={21} />
        </p>
      </Field>
      <Inset pic={PICS.duck} seed={557} className="ix-in-duck" sizes="(min-width: 900px) 300px, 70vw" />
      <Field seed={56} tone="paper" paper={2} className="ix-alm-slip ix-slip-e ix-kalrot ix-card">
        <Tape seed={561} ink="lilac" at="s" />
        <h3 lang="sv">{t('home.max.kalrotTitle', { defaultValue: 'Kålrot, in six dates' })}</h3>
        <p>
          {t('home.max.kalrotLede', {
            defaultValue:
              'Brassica napus, a cross of cabbage and turnip with 38 chromosomes. In Sweden it is kålrot and goes into rotmos, mashed with potato beside salted pork knuckle. In Finland it is the Christmas lanttulaatikko.',
          })}
          <Mark n={22} />
        </p>
        <Inset pic={PICS.section} seed={562} className="ix-in-section" sizes="(min-width: 900px) 160px, 40vw" />
        <ol className="ix-hist">
          {history.map(([y, line], i) => [
            i === 3 ? (
              <li key="pic" className="ix-hist-pic" aria-hidden="true">
                <Inset pic={PICS.navet} seed={563} className="ix-in-navet" sizes="160px" />
              </li>
            ) : null,
            i === 2 || i === 5 ? (
              <li key={`ph${i}`} className="ix-hist-pic ix-ph" aria-hidden="true">
                <Inset pic={i === 2 ? PICS.scarab : PICS.mirror} seed={564 + i} className={`ix-in-ph-hist ix-in-ph-hist-${i}`} sizes="140px" />
              </li>
            ) : null,
            <li key={y}>
              <b>{y}</b> {line}
            </li>,
          ])}
        </ol>
        <Cut pic={PICS.carved} className="ix-c-carved ix-fore" seed={57} depth={2} sizes="140px" />
      </Field>
    </aside>
  );
}

// ── the premise ───────────────────────────────────────────────────────

function Premise({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rp-premise ix-premise" aria-labelledby="rp-premise">
      <Ground pic={PICS.gCelestial} seed={1721} sizes="(min-width: 900px) 50vw, 120vw" place={{ x: '-6%', y: '-2%', w: '112%', h: '46%', xm: '-10%', ym: '0%', wm: '120%', hm: '36%' }} />
      <Ground pic={PICS.gMushroomers} seed={1722} place={{ x: '-6%', y: '40%', w: '112%', h: '38%', xm: '-14%', ym: '34%', wm: '128%', hm: '36%' }} />
      <Ground pic={PICS.gLobsterpots} seed={1723} place={{ x: '-6%', y: '72%', w: '112%', h: '32%', xm: '-6%', ym: '68%', wm: '116%', hm: '34%' }} />
      <Blob id="premise" seed={606} rough={0.28} spikes={0.06} className="ix-bg ix-bg-premise" register={register} />
      <Cut pic={PICS.section} className="ix-c-section" seed={61} depth={2} sizes="(min-width: 900px) 24vw, 50vw" />
      <Cut pic={PICS.insects} className="ix-c-insects" seed={62} depth={5} sizes="(min-width: 900px) 34vw, 80vw" />
      <Cut pic={PICS.market} className="ix-c-market" seed={63} depth={4} sizes="(min-width: 900px) 22vw, 50vw" />
      <Shape kind="scribble" seed={1724} ink="chart" place={{ x: '58%', y: '16%', w: '30%', h: '12%', xm: '40%', ym: '12%', wm: '58%', hm: '5%' }} />
      <Shape kind="star" seed={1725} ink="tang" place={{ x: '70%', y: '56%', w: 'clamp(120px, 16vw, 220px)', h: 'clamp(120px, 16vw, 220px)', xm: '64%', ym: '48%' }} />
      <Field seed={64} tone="cobalt" className="ix-poster-field">
        <h2 id="rp-premise" className="rp-poster ix-poster">
          {t('premise.title', { defaultValue: 'The hall bent steel for thirty-five years. Now it bends liquids.' })}
          <Mark n={8} />
        </h2>
      </Field>
      <Inset pic={PICS.bass} seed={640} className="ix-in-bass" sizes="(min-width: 900px) 300px, 70vw" />
      <div className="rp-story ix-story">
        <Field seed={65} tone="paper" className="ix-frag ix-frag-0">
          <Tape seed={651} ink="pink" at="s" />
          <p>{t('home.max.story1', { defaultValue: 'When we took the foundry over, everyone told us to warm it up with something on the walls, carpet, a smaller light.' })}</p>
        </Field>
        <Inset pic={PICS.shrike} seed={652} className="ix-in-shrike" sizes="(min-width: 900px) 220px, 44vw" />
        <Field seed={66} tone="lilac" className="ix-frag ix-frag-1">
          <img className="ix-float" src={srcOf(PICS.teapot, 360)} width={360} height={258} alt="" aria-hidden="true" loading="lazy" decoding="async" suppressHydrationWarning />
          <p>
            {t('home.max.story2', {
              defaultValue: 'We took the walls back to lime plaster instead, kept the board-formed concrete with the patches where the rebar cages sat, and hung twenty-four bulbs at nine per cent.',
            })}
          </p>
        </Field>
        <Inset pic={PICS.tortoise} seed={671} className="ix-in-tort" sizes="(min-width: 900px) 140px, 34vw" />
        <Field seed={67} tone="tang" className="ix-frag ix-frag-2">
          <p>
            {t('home.max.story3', {
              defaultValue: 'Then we built a menu that could survive in here. Every course is set into a sphere: bound with alginate, dropped into a calcium bath, and held until it is bitten.',
            })}
          </p>
        </Field>
        <Inset pic={PICS.spacewalk} seed={672} className="ix-in-space" sizes="(min-width: 900px) 280px, 64vw" />
        <Inset pic={PICS.steelworker} seed={673} className="ix-in-steel" sizes="(min-width: 900px) 180px, 40vw" />
        <Field seed={68} tone="violet" className="ix-frag ix-frag-3">
          <Tape seed={681} ink="chart" at="e" />
          <p className="ix-frag-big">
            {t('home.max.story4', { defaultValue: 'It is the same trade as the one this building was built for. Something liquid is given a shape it keeps until it is put under load.' })}
            <Mark n={9} />
          </p>
        </Field>
        <Inset pic={PICS.wineglass} seed={694} className="ix-ph ix-in-ph-glass" sizes="40vw" />
        <Field seed={69} tone="chart" className="ix-frag ix-frag-4">
          <p>{t('home.max.dutch1', { defaultValue: 'The Dutch painted their banquets so the lemon was always half peeled and the glass half drunk, a feast caught at the moment before it is gone.' })}</p>
        </Field>
        <Inset pic={PICS.radish} seed={692} className="ix-in-radish" sizes="(min-width: 900px) 200px, 40vw" />
        <Field seed={70} tone="pink" className="ix-frag ix-frag-5">
          <Cut pic={PICS.lobstercup} className="ix-fore ix-fore-bl" seed={701} depth={6} sizes="110px" />
          <p>
            {t('home.max.dutch2', {
              defaultValue: 'We serve it that way. Each sphere holds for about four minutes at the table before the skin starts to give, so the plate arrives, you are told what it is in one sentence, and then it is yours.',
            })}
            <Mark n={10} />
          </p>
        </Field>
      </div>
      <p className="rp-story-link ix-story-link">
        <RrLink to="/rebar-rutabaga/house" className="rp-textlink ix-link">
          {t('home.premiseCta', { defaultValue: 'The story of the house' })}
          <Squiggle seed={67} />
        </RrLink>
      </p>
    </section>
  );
}

// ── the rail ──────────────────────────────────────────────────────────

const SPHERE_TONES = ['chart', 'verm', 'pink', 'cobalt', 'chart', 'verm', 'pink', 'cobalt', 'chart'] as const;

function cousinLine(id: string, t: TFunction): string {
  switch (id) {
    case 'birch-caviar':
      return t('home.max.cousinBirch', { defaultValue: 'Mimas, 396 km across, is to Titan, 5,150 km, as this 2 mm pearl is to the 26 mm rye air. Both are 1 to 13.' });
    case 'rye-espuma':
      return t('home.max.cousinRye', { defaultValue: 'Pluto, 2,377 km, is to the Moon, 3,475 km, as the rye air is to the 38 mm rutabaga. Both are 0.684 to 1.' });
    case 'oyster-reverse':
      return t('home.max.cousinOyster', { defaultValue: 'Earth, 12,742 km, is to the Moon as the oyster is to the 6 mm marrow pearls. Both are 11 to 3.' });
    case 'rutabaga-400':
      return t('home.max.cousinRutabaga', { defaultValue: 'The Moon is to Europa, 3,122 km, as the rutabaga is to the 34 mm reindeer smoke, within half a per cent.' });
    case 'cod-nitro':
      return t('home.max.cousinCod', { defaultValue: 'Europa is to Triton, 2,705 km, as the cod is to the 26 mm rye air. Both are 15 to 13.' });
    case 'marrow-pearls':
      return t('home.max.cousinMarrow', { defaultValue: 'Io, 3,643 km, is to Charon, 1,212 km, as a marrow pearl is to a birch pearl. Both are 3 to 1.' });
    case 'reindeer-smoke':
      return t('home.max.cousinReindeer', { defaultValue: 'Titan is to Charon as the reindeer smoke is to the 8 mm gravel. Both are 17 to 4.' });
    case 'cloudberry-frozen':
      return t('home.max.cousinCloudberry', { defaultValue: 'Enceladus, 504 km, is to Mimas as the cloudberry is to the 22 mm oyster. Both are 14 to 11.' });
    default:
      return t('home.max.cousinGravel', { defaultValue: 'Uranus, 50,724 km, is to Jupiter, 139,822 km, as the gravel is to the oyster. Both are 4 to 11.' });
  }
}

function bodyName(b: Body, t: TFunction): string {
  switch (b) {
    case 'Mimas':
      return t('home.max.bodyMimas', { defaultValue: 'Mimas, a moon of Saturn' });
    case 'Pluto':
      return t('home.max.bodyPluto', { defaultValue: 'Pluto, a dwarf planet' });
    case 'Earth':
      return t('home.max.bodyEarth', { defaultValue: 'Earth' });
    case 'Moon':
      return t('home.max.bodyMoon', { defaultValue: 'The Moon, in false colour' });
    case 'Europa':
      return t('home.max.bodyEuropa', { defaultValue: 'Europa, a moon of Jupiter' });
    case 'Io':
      return t('home.max.bodyIo', { defaultValue: 'Io, a moon of Jupiter' });
    case 'Titan':
      return t('home.max.bodyTitan', { defaultValue: 'Titan, a moon of Saturn' });
    case 'Enceladus':
      return t('home.max.bodyEnceladus', { defaultValue: 'Enceladus, a moon of Saturn' });
    case 'Uranus':
      return t('home.max.bodyUranus', { defaultValue: 'Uranus' });
    default:
      return b;
  }
}

/** The crane rail: nine spheres hang from a trolley track, each on a cable as long as it is wide, at true size. */
function Rail({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const fmt = useLocaleFormat();
  const [at, setAt] = useState(3);
  const beamTop = useMemo(() => wobbleLine({ seed: 71, x1: 0, y1: 6, x2: 1000, y2: 6, amp: 2.4, step: 8 }), []);
  const beamBottom = useMemo(() => wobbleLine({ seed: 72, x1: 0, y1: 18, x2: 1000, y2: 18, amp: 2, step: 8 }), []);
  const lattice = useMemo(() => {
    const r = rng(73);
    return Array.from({ length: 64 }, (_, i) => {
      const x = i * 15.6 + r() * 5;
      return wobbleLine({ seed: 740 + i, x1: x, y1: 18, x2: x + 6 + r() * 6, y2: 6, amp: 0.8 });
    }).join('');
  }, []);
  // each sphere hangs on its own length of cable and each cousin card takes its own width, tilt, drop and shape, so the
  // nine hang as a ragged line and never as rows
  const hangs = useMemo(() => {
    const r = rng(1790);
    const tones = ['cobalt', 'verm', 'ox', 'violet', 'teal', 'deep', 'tang', 'pink', 'cobalt'] as const;
    return COURSES.map((_, i) => ({
      drop: Math.round((i % 2 ? 70 : 0) + r() * 90),
      tone: tones[i]!,
      clip: i % 3 === 0 ? polygonCss({ seed: 1791 + i, roughness: 0.13, spikes: 0.03 }) : i % 3 === 1 ? tagCss(1791 + i) : jitterPolygonCss({ seed: 1791 + i, tear: 4, perSide: 16 }),
      style: {
        '--hy': `${Math.round(-16 + r() * 70)}px`,
        '--hw': `${Math.round(150 + r() * 70)}px`,
        '--hr': `${((r() * 2 - 1) * 5).toFixed(1)}deg`,
        '--hx': `${Math.round((r() * 2 - 1) * 18)}px`,
        '--hp': `${Math.round(66 + r() * 74)}px`,
        '--hlr': `${((r() * 2 - 1) * 7).toFixed(1)}deg`,
      } as CSSProperties,
    }));
  }, []);
  return (
    <section className="rp-rail ix-rail ix-torn" aria-labelledby="rp-courses" style={{ clipPath: tornTop(1801) }}>
      <Lip seed={706} tone="cobalt" />
      <Ground pic={PICS.gLocomotion} seed={1731} place={{ x: '-4%', y: '0%', w: '62%', h: '56%', xm: '-10%', ym: '0%', wm: '120%', hm: '34%' }} />
      <Ground pic={PICS.gNeedlework} seed={1734} place={{ x: '-6%', y: '50%', w: '112%', h: '54%', xm: '-10%', ym: '48%', wm: '120%', hm: '56%' }} />
      <Ground pic={PICS.gMushroomers} seed={1733} place={{ x: '52%', y: '-2%', w: '54%', h: '56%', xm: '30%', ym: '30%', wm: '84%', hm: '22%' }} />
      <Blob id="rail-a" seed={707} rough={0.3} spikes={0.05} className="ix-bg ix-bg-rail" register={register} />
      <Cut pic={PICS.eyeRing} className="ix-c-seam ix-c-seam-rail" seed={705} depth={5} sizes="120px" />
      <Cut pic={PICS.stag} className="ix-c-stag" seed={75} depth={6} sizes="160px" />
      <Cut pic={PICS.slag} className="ix-c-slag" seed={76} depth={2} sizes="(min-width: 900px) 20vw, 40vw" />
      <Cut pic={PICS.ladybird} className="ix-c-railbird" seed={77} depth={4} sizes="(min-width: 900px) 16vw, 30vw" />
      <Shape kind="arrow" seed={1734} ink="ox" place={{ x: '44%', y: '18%', w: 'clamp(120px, 16vw, 240px)', h: 'clamp(60px, 8vw, 120px)', xm: '56%', ym: '24%' }} />
      <Shape kind="splat" seed={1735} ink="teal" place={{ x: '-4%', y: '50%', w: 'clamp(160px, 22vw, 320px)', h: 'clamp(140px, 18vw, 260px)', xm: '-12%', ym: '44%' }} />
      <Field seed={77} tone="chart" as="header" className="rp-rail-head ix-rail-head">
        <Cut pic={PICS.spoon} className="ix-fore ix-fore-tr" seed={771} depth={6} sizes="100px" />
        <p className="rp-kicker ix-kicker">{t('home.coursesKicker', { defaultValue: 'The bill of fare' })}</p>
        <h2 id="rp-courses" className="rp-rail-title ix-gloock">
          {t('home.coursesTitle', { defaultValue: 'Nine spheres, from two millimetres to thirty-eight.' })}
          <Mark n={11} />
        </h2>
      </Field>
      <Inset pic={PICS.deer} seed={778} className="ix-in-deer" sizes="(min-width: 900px) 320px, 72vw" />
      <Field seed={79} tone="sky" className="ix-rail-head2">
        <Tape seed={791} ink="verm" at="e" />
        <p className="rp-rail-lede">
          {t('home.coursesLede', {
            defaultValue:
              'Each course is drawn at the size it arrives. The smallest is a birch-sap pearl you take three hundred of on one spoon; the largest is a single ravioli of 400-day rutabaga that holds until it reaches 62 °C.',
          })}
        </p>
        <Inset pic={PICS.chair} seed={792} className="ix-ph ix-in-ph-spoon" sizes="140px" />
        <p className="ix-rail-cousins">
          {t('home.max.cousinsLede', {
            defaultValue:
              'Under each sphere hangs a cousin from the solar system, chosen so that two bodies stand in the same proportion as two spheres.',
          })}
          <Mark n={12} />
        </p>
      </Field>
      <Inset pic={PICS.watch} seed={779} className="ix-in-watch2" sizes="(min-width: 900px) 160px, 40vw" />
      <Inset pic={PICS.plantspec} seed={780} className="ix-in-plant" sizes="(min-width: 900px) 200px, 50vw" />
      <div className="rp-rail-scroll ix-rail-scroll" tabIndex={-1}>
        <div className="rp-rail-track ix-rail-track" style={{ ['--at' as string]: at }}>
          <div className="rp-rail-beam ix-beam" aria-hidden="true">
            <svg viewBox="0 0 1000 24" preserveAspectRatio="none" width="100%" height="24" focusable="false">
              <path d={beamTop} stroke="currentColor" strokeWidth="2.4" fill="none" />
              <path d={beamBottom} stroke="currentColor" strokeWidth="1.4" fill="none" />
              <path d={lattice} stroke="currentColor" strokeWidth="1" fill="none" opacity=".7" />
            </svg>
            <span className="rp-trolley ix-trolley">
              <svg viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
                <path d={blobPath({ seed: 78, cx: 50, cy: 50, r: 46, roughness: 0.16, spikes: 0.05, aspect: 1 })} />
              </svg>
            </span>
          </div>
          <ol className="rp-rail-list ix-rail-list">
            {COURSES.map((c, i) => {
              const text = courseText(c.id, t);
              const size = Math.max(8, c.diameterMm * PX_PER_MM);
              const cousin = COUSINS[c.id];
              const pic = BODY_PIC[cousin.body];
              return (
                <li key={c.id} className={`rp-hang ix-hang ix-hang-${i} ix-ct-${hangs[i]!.tone}${i % 3 === 0 ? ' ix-cousin-round' : i % 3 === 1 ? ' ix-cousin-tag' : ''}`} style={hangs[i]!.style} onMouseEnter={() => setAt(i)} onFocus={() => setAt(i)}>
                  <RrLink to={`/rebar-rutabaga/menu/${c.id}`} className="rp-hang-link ix-hang-link">
                    <span className="rp-cable ix-cable" style={{ blockSize: `${28 + size + hangs[i]!.drop}px` }} aria-hidden="true">
                      <svg viewBox="0 0 4 100" preserveAspectRatio="none" focusable="false">
                        <path d={wobbleLine({ seed: 800 + i, x1: 2, y1: 0, x2: 2, y2: 100, amp: 1.2 })} />
                      </svg>
                    </span>
                    <span className={`rp-sphere ix-sphere ix-t-${SPHERE_TONES[i]}`} aria-hidden="true" style={{ inlineSize: size, blockSize: size }}>
                      <SphereSkin i={i} register={register} />
                    </span>
                    <span className="ix-hang-label">
                      <span className="ix-hang-label-bg ix-tag-bg" aria-hidden="true" style={{ clipPath: tagCss(840 + i) }} />
                      <span className="rp-hang-no">{String(c.no).padStart(2, '0')}</span>
                      <span className="rp-hang-name">{text.name}</span>
                      <span className="rp-hang-spec">
                        <bdi>
                          {t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })} ·{' '}
                          {t('site.course.temp', { defaultValue: '{{temp}} °C', temp: c.tempC })}
                        </bdi>
                      </span>
                    </span>
                  </RrLink>
                  <div className="ix-cousin">
                    <span className="ix-cousin-bg" aria-hidden="true" style={{ clipPath: hangs[i]!.clip }} />
                    {pic ? (
                      <span className="ix-cousin-pic" aria-hidden="true">
                        <img
                          src={`${DIR}/${pic}-180.webp`}
                          srcSet={`${DIR}/${pic}-180.webp 180w, ${DIR}/${pic}-360.webp 360w`}
                          sizes="120px"
                          width={360}
                          height={360}
                          alt=""
                          loading="lazy"
                          decoding="async"
                          suppressHydrationWarning
                          style={{ clipPath: polygonCss({ seed: 960 + i, roughness: 0.15, spikes: 0.04 }) }}
                        />
                      </span>
                    ) : null}
                    <p className="ix-cousin-name">
                      {bodyName(cousin.body, t)}
                      <span className="ix-cousin-km">
                        {' '}
                        <bdi>{t('home.max.km', { defaultValue: '{{km}} km', km: fmt.number(Math.round(BODY_KM[cousin.body])) })}</bdi>
                      </span>
                    </p>
                    <p className="ix-cousin-line">{cousinLine(c.id, t)}</p>
                  </div>
                </li>
              );
            })}
          </ol>
        </div>
      </div>
    </section>
  );
}

// ── the figures ───────────────────────────────────────────────────────

function Figures({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const notes = [
    t('home.fig1963', { defaultValue: 'The year the hall was poured. The floor is the original slab.' }),
    t('home.figLight', { defaultValue: 'Twenty-four tungsten bulbs, dimmed to nine per cent of forty watts.' }),
    t('home.figCovers', { defaultValue: 'Covers a seating, and never one more. There is no bar to wait at.' }),
    t('home.figDays', { defaultValue: 'Days the signature rutabaga spends in salt before it is a sphere.' }),
  ];
  return (
    <section className="rp-figures ix-figures ix-torn" aria-labelledby="rp-figures" style={{ clipPath: tornTop(1802) }}>
      <Ground pic={PICS.gAnatomy} seed={1741} place={{ x: '-6%', y: '-2%', w: '50%', h: '96%', xm: '-10%', ym: '0%', wm: '120%', hm: '46%' }} />
      <Ground pic={PICS.gSaturn} seed={1747} place={{ x: '40%', y: '-2%', w: '66%', h: '40%', xm: '-10%', ym: '26%', wm: '120%', hm: '26%' }} />
      <Ground pic={PICS.gCrab} seed={1742} place={{ x: '46%', y: '30%', w: '60%', h: '76%', xm: '-10%', ym: '50%', wm: '120%', hm: '52%' }} />
      <Blob id="figures" seed={1010} rough={0.26} spikes={0.07} speed={0.07} className="ix-bg ix-bg-figures" register={register} />
      <Lip seed={1009} tone="chart" />
      <Cut pic={PICS.navet} className="ix-c-seam ix-c-seam-figures" seed={1008} depth={5} sizes="120px" />
      <Cut pic={PICS.eyePlate} className="ix-c-eyeplate" seed={81} depth={3} sizes="(min-width: 900px) 40vw, 90vw" />
      <Cut pic={PICS.crystal} className="ix-c-crystal" seed={88} depth={5} sizes="120px" />
      <Cut pic={PICS.bessemer} className="ix-c-figsteel" seed={89} depth={2} sizes="(min-width: 900px) 24vw, 44vw" />
      <Cut pic={PICS.mirror} seed={1743} depth={4} sizes="140px" place={{ x: '46%', y: '6%', w: 'clamp(70px, 8vw, 120px)', xm: '78%', ym: '30%', r: 12, z: 2 }} />
      <Cut pic={PICS.steelworker} seed={1744} depth={2} sizes="(min-width: 900px) 18vw, 40vw" place={{ x: '30%', y: '58%', w: 'clamp(130px, 17vw, 240px)', xm: '-4%', ym: '40%', wm: '40%', r: -5 }} />
      <Shape kind="star" seed={1745} ink="lilac" place={{ x: '40%', y: '34%', w: 'clamp(120px, 15vw, 210px)', h: 'clamp(120px, 15vw, 210px)', xm: '70%', ym: '46%' }} />
      <Shape kind="bolt" seed={1746} ink="chart" place={{ x: '92%', y: '40%', w: 'clamp(40px, 4vw, 60px)', h: '50%', xm: '88%', ym: '60%', hm: '24%' }} />
      <Field seed={82} tone="chart" className="ix-fig-kicker">
        <h2 id="rp-figures" className="rp-kicker ix-kicker ix-curved-h">
          <span className="ix-sr">{t('home.figuresTitle', { defaultValue: 'The house in four figures' })}</span>
          <Curved id="ix-fig-arc" seed={821} text={t('home.figuresTitle', { defaultValue: 'The house in four figures' })} />
        </h2>
      </Field>
      <Field seed={83} tone="verm" className="ix-sentence-field">
        <p className="rp-sentence ix-sentence">
          {t('home.sentPoured', { defaultValue: 'Poured in' })} <em className="ix-picnum ix-picnum-0">1963</em>
          <Mark n={1} />. {t('home.sentLit', { defaultValue: 'Lit at' })} <em className="ix-picnum ix-picnum-1">9&nbsp;%</em>
          <Mark n={2} />. <em className="ix-picnum ix-picnum-2">22</em>
          <Mark n={3} /> {t('home.sentCovers', { defaultValue: 'covers, never one more.' })} <em className="ix-picnum ix-picnum-3">400</em>
          <Mark n={4} /> {t('home.sentDays', { defaultValue: 'days in salt.' })}
        </p>
      </Field>
      <Inset pic={PICS.lobstercup} seed={831} className="ix-ph ix-in-ph-cup" sizes="140px" />
      <ol className="rp-notes ix-notes">
        {notes.map((n, i) => [
          i === 2 ? (
            <li key="pic" className="ix-note-pic" aria-hidden="true">
              <Cut pic={PICS.wineglass} className="ix-cut-flow" seed={869} depth={3} sizes="140px" />
            </li>
          ) : null,
          <Field key={i} as="li" seed={84 + i} tone={(['paper', 'pink', 'deep', 'sky'] as const)[i]!} id={`rp-note-${i + 1}`} className={`ix-note ix-note-${i}`}>
            <svg className="ix-note-arrow" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path d={arrowPath({ seed: 860 + i, x1: 92, y1: 90, x2: 10, y2: 12, w: 6, head: 2.8 })} />
            </svg>
            <span className="ix-note-n" aria-hidden="true">
              {i + 1}
            </span>{' '}
            {n}
          </Field>,
        ])}
      </ol>
    </section>
  );
}

// ── the doors ─────────────────────────────────────────────────────────

function Doors({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const doors = [
    {
      to: '/rebar-rutabaga/rooms' as const,
      title: t('home.doorRooms', { defaultValue: 'The rooms' }),
      body: t('home.doorRoomsBody', {
        defaultValue: 'A working weighbridge at the door, a hall thirty-one metres long, the calcium bath behind glass, and a private room hung with the foundry’s bending templates.',
      }),
      note: 13,
      pic: PICS.market,
      tone: 'pink',
    },
    {
      to: '/rebar-rutabaga/kitchen' as const,
      title: t('home.doorKitchen', { defaultValue: 'The kitchen' }),
      body: t('home.doorKitchenBody', {
        defaultValue: 'Nine cooks for twenty-two guests, six ways to set a liquid, and eleven producers within a day’s drive, plus one family in Norrbotten who will not say where the cloudberries grow.',
      }),
      note: 14,
      pic: PICS.screen,
      tone: 'chart',
    },
    {
      to: '/rebar-rutabaga/cellar' as const,
      title: t('home.doorCellar', { defaultValue: 'The cellar' }),
      body: t('home.doorCellarBody', {
        defaultValue: 'Eight pours for nine courses (the first needs nothing), a juice pairing pressed that afternoon, and 1,400 bottles in the old oil store at eleven degrees.',
      }),
      note: 15,
      pic: PICS.slag,
      tone: 'verm',
    },
  ];
  return (
    <section className="rp-doors ix-doors ix-torn" aria-labelledby="rp-doors" style={{ clipPath: tornTop(1804) }}>
      <Ground pic={PICS.gMarbled} seed={1751} place={{ x: '-6%', y: '-2%', w: '56%', h: '104%', xm: '-10%', ym: '0%', wm: '120%', hm: '40%' }} />
      <Ground pic={PICS.gInsects6} seed={1752} place={{ x: '44%', y: '-2%', w: '62%', h: '60%', xm: '-10%', ym: '36%', wm: '120%', hm: '30%' }} />
      <Ground pic={PICS.gLobsterpots} seed={1753} place={{ x: '40%', y: '56%', w: '66%', h: '48%', xm: '-10%', ym: '68%', wm: '120%', hm: '34%' }} />
      <Blob id="doors" seed={1111} rough={0.3} spikes={0.05} className="ix-bg ix-bg-doors" register={register} />
      <Lip seed={1110} tone="ox" />
      <Cut pic={PICS.carved} className="ix-c-seam ix-c-seam-doors" seed={1113} depth={5} sizes="140px" />
      <Cut pic={PICS.eyePlate} className="ix-c-doorsteel" seed={1114} depth={2} sizes="(min-width: 900px) 15vw, 30vw" />
      <Cut pic={PICS.insects} className="ix-c-doorbugs" seed={1112} depth={3} sizes="(min-width: 900px) 30vw, 60vw" />
      <Cut pic={PICS.doorkey} seed={1753} depth={4} sizes="80px" place={{ x: '2%', y: '20%', w: 'clamp(36px, 4vw, 60px)', xm: '88%', ym: '2%', r: -14, z: 2 }} />
      <Cut pic={PICS.wineglass} seed={1754} depth={3} sizes="(min-width: 900px) 120px, 26vw" place={{ x: '88%', y: '46%', w: 'clamp(80px, 9vw, 130px)', xm: '76%', ym: '84%', r: 8, z: 2 }} />
      <Cut pic={PICS.oysterplate} seed={1755} depth={5} sizes="160px" place={{ x: '60%', y: '64%', w: 'clamp(110px, 12vw, 180px)', xm: '2%', ym: '62%', r: -10, z: 2 }} />
      <Shape kind="scribble" seed={1756} ink="violet" place={{ x: '6%', y: '70%', w: '30%', h: '22%', xm: '4%', ym: '30%', wm: '80%', hm: '6%' }} />
      <Shape kind="splat" seed={1757} ink="sky" place={{ x: '68%', y: '6%', w: 'clamp(150px, 20vw, 280px)', h: 'clamp(150px, 20vw, 280px)', xm: '56%', ym: '50%' }} />
      <Field seed={91} tone="cobalt" className="ix-doors-head">
        <h2 id="rp-doors" className="rp-kicker ix-wet ix-doors-title">
          {t('home.doorsTitle', { defaultValue: 'Three doors off the hall.' })}
        </h2>
      </Field>
      <ul className="ix-door-list">
        {doors.map((d, i) => (
          <li key={d.to} className={`ix-door-li ix-door-li-${i}`}>
            <Blob id={`door-${i}`} seed={1200 + i} r={46} rough={0.18} spikes={0.04} speed={0.06} className={`ix-door-shape ix-t-${d.tone} ix-stretch`} register={register} edge light={d.tone !== 'verm'} />
            <Cut pic={d.pic} className={`ix-c-door ix-c-door-${i}`} seed={1300 + i} depth={(i + 2) as 2 | 3 | 4} sizes="(min-width: 900px) 18vw, 40vw" />
            <Link to={d.to} className={`rp-door ix-door ix-t-${d.tone}`}>
              <span className="rp-door-name">{d.title}</span>
              <span className="rp-door-body">{d.body}</span>
              <span className="rp-door-go">{t('home.doorMore', { defaultValue: 'Go in' })} →</span>
            </Link>
            <span className="ix-door-note">
              <Mark n={d.note} />
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

// ── the footnotes and the catalogue ───────────────────────────────────

function Footnotes({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const notes: [number, string][] = [
    [5, t('home.max.note5', { defaultValue: 'Two stars. The first came in 2023, the second in 2025, and the inspector’s only note was about the chairs.' })],
    [6, t('home.max.note6', { defaultValue: 'Wednesday to Saturday, doors at 17:15 and 20:30. Tuesdays the hall is booked for private dining; on Sunday and Monday it is dark. Closed all July, the week of midsummer and 22 December to 7 January.' })],
    [7, t('home.max.note7', { defaultValue: 'The menu is 1,450 kronor a guest. The wine pairing is 950 more and the juice pairing 650.' })],
    [8, t('home.max.note8', { defaultValue: 'The foundry cut and bent reinforcing bar from 1963 to 1998, thirty-five years, then stood empty for twenty-one before it opened as a dining room in 2021.' })],
    [9, t('home.max.note9', { defaultValue: 'Spherification was documented by Unilever in the 1950s and taken into modern kitchens by Ferran and Albert Adrià’s team at El Bulli.' })],
    [10, t('home.max.note10', { defaultValue: 'In direct spherification the skin keeps thickening inward until the whole ball is jelly, which is why a sphere is eaten at once. Reverse spheres keep for hours.' })],
    [11, t('home.max.note11', { defaultValue: 'Diameters as served, across the sphere. The rail draws them at 3.78 screen pixels to the millimetre, the 96 dpi reference pixel, so on most screens they are life size.' })],
    [12, t('home.max.note12', { defaultValue: 'Sizes of the bodies are mean diameters, twice the mean radius in NASA JPL’s tables of planets and satellites. Every pair agrees with its two spheres to within half a per cent. The pictures are not to scale with one another.' })],
    [13, t('home.max.note13', { defaultValue: 'The hall measures thirty-one by fourteen metres under one crane rail, which carries nothing now.' })],
    [14, t('home.max.note14', { defaultValue: 'Nine cooks for twenty-two guests is a cook for every two and a half chairs.' })],
    [15, t('home.max.note15', { defaultValue: 'The oil store sits below the hall floor, where the foundry kept the oil for its bending machines.' })],
    [16, t('home.max.note16', { defaultValue: 'Seatings at 17:30 and 20:45, each two hours and fifty minutes at the table.' })],
    [17, t('home.max.note17', { defaultValue: 'So tables for March open on 1 January at 09:00 Stockholm time, and tables for April on 1 February.' })],
    [18, t('home.max.note18', { defaultValue: 'Every picture on this page is in the public domain or is NASA media. Each is listed below with its maker and its museum.' })],
    [19, t('home.max.note19', { defaultValue: 'Astronomical seasons, from the instants of the equinoxes and solstices by Jean Meeus’s formulas in Astronomical Algorithms, to within the hour.' })],
    [20, t('home.max.note20', { defaultValue: 'Sunrise to sunset at Gustaf Adolfs torg, by the solar position method the US NOAA publishes, with the sun’s upper edge and refraction counted.' })],
    [21, t('home.max.note21', { defaultValue: 'The Moon’s mean age since the new moon of 6 January 2000, over a mean month of 29.53 days. The real Moon can run half a day either side.' })],
    [22, t('home.max.note22', { defaultValue: 'From Wikipedia’s articles Rutabaga and Kålrot, and Merriam-Webster for the first English use. The cross of cabbage and turnip is the Triangle of U, published by Woo Jang-choon in 1935.' })],
  ];
  // a seeded scatter: each note its own width, tilt and drop, so the notes read as slips pinned up by hand
  const r = rng(1499);
  const shape = notes.map(() => ({
    '--fw': `${Math.round(24 + r() * 18)}%`,
    '--fr': `${((r() * 2 - 1) * 3.2).toFixed(2)}deg`,
    '--fy': `${Math.round(r() * 30)}px`,
    '--fx': `${Math.round(r() * 14)}%`,
  }));
  // pictures threaded between the slips, after these notes
  const threads: Record<number, { pic: Pic; seed: number; depth: 1 | 2 | 3 | 4 | 5 | 6 }> = {
    5: { pic: PICS.chair, seed: 1436, depth: 3 },
    7: { pic: PICS.eyeRing, seed: 1431, depth: 5 },
    10: { pic: PICS.hands, seed: 1432, depth: 3 },
    12: { pic: PICS.teapot, seed: 1437, depth: 4 },
    14: { pic: PICS.dragonbowl, seed: 1433, depth: 6 },
    16: { pic: PICS.navet, seed: 1438, depth: 5 },
    18: { pic: PICS.mushrooms, seed: 1434, depth: 4 },
    21: { pic: PICS.stag, seed: 1435, depth: 5 },
    6: { pic: PICS.scarab, seed: 1439, depth: 4 },
    8: { pic: PICS.candlestick, seed: 1440, depth: 3 },
    9: { pic: PICS.oysterplate, seed: 1441, depth: 5 },
    11: { pic: PICS.spoon, seed: 1442, depth: 4 },
    13: { pic: PICS.crystal, seed: 1443, depth: 6 },
    15: { pic: PICS.mirror, seed: 1444, depth: 3 },
    17: { pic: PICS.ladybird, seed: 1445, depth: 5 },
    19: { pic: PICS.nautilus, seed: 1446, depth: 4 },
    20: { pic: PICS.eyePlate, seed: 1447, depth: 3 },
    22: { pic: PICS.carved, seed: 1448, depth: 6 },
  };
  return (
    <section className="ix-footnotes ix-torn" aria-labelledby="ix-footnotes-title" style={{ clipPath: tornTop(1806) }}>
      <Lip seed={1400} tone="cobalt" />
      <Ground pic={PICS.gNeedlework} seed={1771} place={{ x: '-6%', y: '0%', w: '64%', h: '30%', xm: '-10%', ym: '0%', wm: '120%', hm: '16%' }} />
      <Ground pic={PICS.gCelestial} seed={1772} sizes="(min-width: 900px) 50vw, 120vw" place={{ x: '44%', y: '0%', w: '62%', h: '30%', xm: '-10%', ym: '16%', wm: '120%', hm: '16%' }} />
      <Ground pic={PICS.gSampler} seed={1773} sizes="(min-width: 900px) 50vw, 120vw" place={{ x: '-8%', y: '34%', w: '60%', h: '34%', xm: '-10%', ym: '32%', wm: '120%', hm: '18%' }} />
      <Ground pic={PICS.gBoats} seed={1774} place={{ x: '46%', y: '42%', w: '60%', h: '30%', xm: '-10%', ym: '50%', wm: '120%', hm: '16%' }} />
      <Ground pic={PICS.gTrains} seed={1775} place={{ x: '-6%', y: '70%', w: '62%', h: '32%', xm: '-10%', ym: '66%', wm: '120%', hm: '18%' }} />
      <Ground pic={PICS.gLocomotion} seed={1776} place={{ x: '50%', y: '74%', w: '56%', h: '28%', xm: '-10%', ym: '84%', wm: '120%', hm: '17%' }} />
      <Shape kind="bolt" seed={1777} ink="tang" place={{ x: '90%', y: '2%', w: 'clamp(40px, 4vw, 60px)', h: '18%', xm: '86%', ym: '1%', hm: '8%' }} />
      <Shape kind="splat" seed={1778} ink="lilac" place={{ x: '30%', y: '26%', w: 'clamp(160px, 22vw, 320px)', h: 'clamp(160px, 22vw, 320px)', xm: '50%', ym: '22%' }} />
      <Blob id="fn-a" seed={1404} rough={0.3} spikes={0.07} speed={0.06} className="ix-bg ix-bg-fn-a" register={register} />
      <Blob id="fn-b" seed={1405} rough={0.34} spikes={0.08} speed={0.09} className="ix-bg ix-bg-fn-b" register={register} />
      <Blob id="fn-c" seed={1406} rough={0.28} spikes={0.06} speed={0.05} className="ix-bg ix-bg-fn-c" register={register} />
      <Cut pic={PICS.octopus} className="ix-c-octopus" seed={1402} depth={2} sizes="(min-width: 900px) 22vw, 44vw" rough={0.2} />
      <Cut pic={PICS.nautilus} className="ix-c-nautilus" seed={1403} depth={4} sizes="160px" />
      <Cut pic={PICS.slag} className="ix-c-fnslag" seed={1407} depth={1} sizes="(min-width: 900px) 26vw, 60vw" />
      <Cut pic={PICS.screen} className="ix-c-fnscreen" seed={1408} depth={2} sizes="(min-width: 900px) 34vw, 80vw" />
      <Field seed={1401} tone="chart" className="ix-fn-head">
        <h2 id="ix-footnotes-title" className="ix-wet">
          {t('home.max.notesTitle', { defaultValue: 'Notes on every figure' })}
        </h2>
      </Field>
      <ol className="ix-fn-list">
        {notes.map(([n, text], i) => {
          const thread = threads[n];
          return [
            <Field key={n} as="li" id={`rp-note-${n}`} seed={1410 + n} tone={(['paper', 'pink', 'paper', 'cobalt', 'paper', 'verm'] as const)[i % 6]!} className="ix-fn" style={shape[i] as CSSProperties}>
              <span className="ix-note-n">{n}</span> {text}
            </Field>,
            thread ? (
              <li key={`p${n}`} className="ix-fn-pic" aria-hidden="true">
                <Cut pic={thread.pic} className="ix-cut-flow" seed={thread.seed} depth={thread.depth} sizes="160px" />
              </li>
            ) : null,
          ];
        })}
      </ol>
      <Catalogue />
    </section>
  );
}

function Catalogue() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const at = (p: Pic) => ({ src: srcOf(p, p.widths[0]!), srcSet: srcSetOf(p), w: p.w, h: p.h, cut: 'cut' in p && p.cut === true });
  const items: [ReturnType<typeof at>, string][] = [
    [at(PICS.wave), t('home.max.picWave', { defaultValue: 'Katsushika Hokusai, Under the Wave off Kanagawa, woodblock print, about 1830 to 1832. The Metropolitan Museum of Art.' })],
    [at(PICS.bessemer), t('home.max.picBessemer', { defaultValue: 'Alfred T. Palmer, a Bessemer converter blowing iron into steel, Republic Steel, Youngstown, Ohio, November 1941. Library of Congress.' })],
    [at(PICS.slag), t('home.max.picSlag', { defaultValue: 'Alfred T. Palmer, slag run off an open-hearth furnace, Republic Steel, Youngstown. Library of Congress.' })],
    [at(PICS.navet), t('home.max.picNavet', { defaultValue: 'Adolphe Millot, navet jaune, the yellow turnip, from the Larousse pour tous. Wikimedia Commons.' })],
    [at(PICS.eyeRing), t('home.max.picEyeRing', { defaultValue: 'A lover’s eye, a British eye miniature painted on ivory. The Metropolitan Museum of Art.' })],
    [at(PICS.eyePlate), t('home.max.picEyePlate', { defaultValue: 'Johann Georg Heck, plate 131 of the Iconographic Encyclopaedia, the anatomy of the eye. Wikimedia Commons.' })],
    [at(PICS.ladybird), t('home.max.picLadybird', { defaultValue: 'House of Fabergé, workmaster Mikhail Perkhin, ladybird pillbox in gold, enamel and diamonds, St Petersburg, 1896 to 1903. Cleveland Museum of Art.' })],
    [at(PICS.stag), t('home.max.picStag', { defaultValue: 'Pierre Joseph Redouté, A Stag Beetle, watercolour on vellum. The Metropolitan Museum of Art.' })],
    [at(PICS.carved), t('home.max.picCarved', { defaultValue: 'Cabbage and Beetle, carved wood, China, Qing dynasty, mid-1700s. Cleveland Museum of Art.' })],
    [at(PICS.section), t('home.max.picSection', { defaultValue: 'Cross section of a red cabbage with a beetle and a caterpillar, from a French florilegium of 1608. Cleveland Museum of Art.' })],
    [at(PICS.insects), t('home.max.picInsects', { defaultValue: 'Johannes Bronckhorst, Studies of Insects, watercolour, the Netherlands, about 1665 to 1727. Cleveland Museum of Art.' })],
    [at(PICS.market), t('home.max.picMarket', { defaultValue: 'Keystone View Company, The central market at Gothenburg, Sweden, stereograph, 1906. Library of Congress.' })],
    [at(PICS.screen), t('home.max.picScreen', { defaultValue: 'Flowering Plants and Vegetables of the Four Seasons, a pair of six-panel screens, Japan, early 1700s. The Metropolitan Museum of Art.' })],
    [at(PICS.nautilus), t('home.max.picNautilus', { defaultValue: 'Franchi and Son, a nautilus shell in gilt mounts, 1800s, after an original of the early 1600s. The Metropolitan Museum of Art.' })],
    [at(PICS.octopus), t('home.max.picOctopus', { defaultValue: 'Red-figure fish plate with octopi, mullet and bream, Paestum, South Italy, about 340 to 330 BCE. Cleveland Museum of Art.' })],
    [at(PICS.crystal), t('home.max.picCrystal', { defaultValue: 'Mounted rock crystal in gold with almandine, Byzantium, 500s to 600s. Cleveland Museum of Art.' })],
    [at(PICS.gCelestial), t('home.max.picCelestial', { defaultValue: 'Albrecht Dürer, Celestial Map of the Northern Sky with the Twelve Zodiac Signs, woodcut, 1515. Art Institute of Chicago.' })],
    [at(PICS.gBoats), t('home.max.picBoats', { defaultValue: 'J. M. W. Turner, Fishing Boats with Hucksters Bargaining for Fish, oil on canvas, 1837 to 1838. Art Institute of Chicago.' })],
    [at(PICS.plantspec), t('home.max.picPlantspec', { defaultValue: 'William Henry Fox Talbot, Two Plant Specimens, 1839. Art Institute of Chicago.' })],
    [at(PICS.gMushroomers), t('home.max.picMushroomers', { defaultValue: 'Alphonse Legros, The Mushroom Gatherers, about 1900. Art Institute of Chicago.' })],
    [at(PICS.gLobsterpots), t('home.max.picLobsterpots', { defaultValue: 'James McNeill Whistler, Lobster Pots, Selsea Bill, 1880 or 1881. Art Institute of Chicago.' })],
    [at(PICS.gSampler), t('home.max.picSampler', { defaultValue: 'A sampler embroidered with a map, England, about 1800. Art Institute of Chicago.' })],
    [at(PICS.gTrains), t('home.max.picTrains', { defaultValue: 'Utagawa Yoshitora, Picture of Steam Locomotives Traveling, woodblock print, 1870. Art Institute of Chicago.' })],
    [at(PICS.gLocomotion), t('home.max.picLocomotion', { defaultValue: 'Eadweard Muybridge, Animal Locomotion, plate 758, 1887. Art Institute of Chicago.' })],
    [at(PICS.gSaturn), t('home.max.picSaturn', { defaultValue: 'Saturn and its rings, a mosaic by the Cassini spacecraft. NASA, JPL and the Space Science Institute.' })],
    [at(PICS.gAnatomy), t('home.max.picAnatomy', { defaultValue: 'Peter Paul Rubens, A Sheet of Anatomical Studies, 1600 to 1610. Art Institute of Chicago.' })],
    [at(PICS.gCrab), t('home.max.picCrab', { defaultValue: 'The Crab Nebula, by the Hubble Space Telescope. NASA, ESA, JPL and Arizona State University.' })],
    [at(PICS.gMarbled), t('home.max.picMarbled', { defaultValue: 'A folio with marbled decoration, 1800s. The Metropolitan Museum of Art.' })],
    [at(PICS.gInsects6), t('home.max.picInsects6', { defaultValue: 'Wenceslaus Hollar, Six Insects, a Caterpillar and a Snail, etching, after 1644. Art Institute of Chicago.' })],
    [at(PICS.gNeedlework), t('home.max.picNeedlework', { defaultValue: 'A needlework picture of the five senses, England, 1601 to 1625. Art Institute of Chicago.' })],
    [at(PICS.gLedger), t('home.max.picLedger', { defaultValue: 'John Carlin, an account book, 1835 to 1856. The Metropolitan Museum of Art.' })],
    [at(PICS.seaweed), t('home.max.picSeaweed', { defaultValue: 'Jean-François Millet, The Seaweed Gatherers, about 1847. Art Institute of Chicago.' })],
    [at(PICS.bass), t('home.max.picBass', { defaultValue: 'Winslow Homer, Life-Size Black Bass, watercolour, 1904. Art Institute of Chicago.' })],
    [at(PICS.shrike), t('home.max.picShrike', { defaultValue: 'Robert Havell after John James Audubon, Great American Shrike, 1834. Art Institute of Chicago.' })],
    [at(PICS.duck), t('home.max.picDuck', { defaultValue: 'Robert Havell after John James Audubon, Harlequin Duck, 1826 to 1839. Art Institute of Chicago.' })],
    [at(PICS.deer), t('home.max.picDeer', { defaultValue: 'John Woodhouse Audubon, Cervus virginianus, the white-tailed deer, 1848. Art Institute of Chicago.' })],
    [at(PICS.radish), t('home.max.picRadish', { defaultValue: 'Utagawa Hiroshige, Mice and Radish, woodblock print, 1840s. Art Institute of Chicago.' })],
    [at(PICS.mushrooms), t('home.max.picMushrooms', { defaultValue: 'Shibata Zeshin, Mushrooms, Meiji period, 1868 to 1912. Art Institute of Chicago.' })],
    [at(PICS.watch), t('home.max.picWatch', { defaultValue: 'Utagawa Hiroshige, Pocket Watch, a surimono print, about 1823. Art Institute of Chicago.' })],
    [at(PICS.spacewalk), t('home.max.picSpacewalk', { defaultValue: 'The NASA astronaut Scott Tingle on a spacewalk outside the International Space Station, 2018. NASA.' })],
    [at(PICS.steelworker), t('home.max.picSteelworker', { defaultValue: 'Arthur Rothstein, a steel worker in a Pittsburgh mill. Library of Congress.' })],
    [at(PICS.wineglass), t('home.max.picWineglass', { defaultValue: 'A wine glass, England, about 1720. Art Institute of Chicago.' })],
    [at(PICS.teapot), t('home.max.picTeapot', { defaultValue: 'Royal Worcester Porcelain Factory, a teapot, 1882. Art Institute of Chicago.' })],
    [at(PICS.candlestick), t('home.max.picCandlestick', { defaultValue: 'A candlestick, Rome, 1765 or 1766. Art Institute of Chicago.' })],
    [at(PICS.chair), t('home.max.picChair', { defaultValue: 'A high-back Windsor chair, America, about 1760. Art Institute of Chicago.' })],
    [at(PICS.scarab), t('home.max.picScarab', { defaultValue: 'A scarab amulet, Egypt, Ptolemaic period, 332 to 30 BCE. Art Institute of Chicago.' })],
    [at(PICS.spoon), t('home.max.picSpoon', { defaultValue: 'Jacob Boelen I, a spoon, about 1696. Art Institute of Chicago.' })],
    [at(PICS.hands), t('home.max.picHands', { defaultValue: 'Leonard Wells Volk, life cast of the hands of Abraham Lincoln, plaster 1860, bronze by 1888. Art Institute of Chicago.' })],
    [at(PICS.lobstercup), t('home.max.picLobstercup', { defaultValue: 'A Nazca cup painted with rows of lobsters or crayfish, Peru, 180 BCE to 500 CE. Art Institute of Chicago.' })],
    [at(PICS.dragonbowl), t('home.max.picDragonbowl', { defaultValue: 'A bowl with dragons, peony scrolls and lingzhi mushrooms, China, Ming dynasty, 1522 to 1566. Art Institute of Chicago.' })],
    [at(PICS.oysterplate), t('home.max.picOysterplate', { defaultValue: 'Theodore Russell Davis, an oyster plate, designed 1879. Art Institute of Chicago.' })],
    [at(PICS.mirror), t('home.max.picMirror', { defaultValue: 'A hand mirror, Egypt, New Kingdom, about 1550 to 1295 BCE. Art Institute of Chicago.' })],
    [at(PICS.tortoise), t('home.max.picTortoise', { defaultValue: 'A tortoise shell painted with the arms of the Behaim family, Nuremberg, late 1500s or later. Art Institute of Chicago.' })],
    [at(PICS.doorkey), t('home.max.picDoorkey', { defaultValue: 'A door key with a flintlock pistol in it, Italy, 1600 to 1700. Art Institute of Chicago.' })],
    [{ src: `${DIR}/paper-letter-light-480.webp`, srcSet: undefined, w: 480, h: 346, cut: false }, t('home.max.picPapers', { defaultValue: 'The papers behind the words are James McNeill Whistler’s Butterfly, Jean-François Millet’s Various Sketches, Nakajima Raisho’s surimono with a kite, and José Guadalupe Posada’s The Snail. Art Institute of Chicago.' })],
    [{ src: `${DIR}/io-180.webp`, srcSet: `${DIR}/io-180.webp 180w, ${DIR}/io-360.webp 360w`, w: 180, h: 180, cut: false }, t('home.max.picPlanets', { defaultValue: 'Mimas and Titan by Cassini, Enceladus and Uranus by Voyager 2, Pluto by New Horizons, Earth by the EPIC camera on DSCOVR, and the Moon, Europa and Io by Galileo. NASA.' })],
    [{ src: '/images/rebar-rutabaga/hall-1600.webp', srcSet: undefined, w: 1600, h: 900, cut: false }, t('home.max.picHall', { defaultValue: 'The hall, a fabrication hall with an overhead crane, standing in for ours.' })],
  ];
  // a broken scatter: every entry its own width, drop, tilt and shape, its neighbour never the same shape, and its
  // picture large beside it, large above it, or cut out and laid over its corner
  const r = rng(1599);
  const kinds = ['torn', 'tag', 'card', 'balloon', 'stamp'] as const;
  const modes = ['beside', 'over', 'above'] as const;
  const tones = ['paper', 'pink', 'chart', 'sky', 'verm', 'cobalt', 'lilac', 'tang', 'violet', 'teal', 'deep'] as const;
  let lastKind = -1;
  let lastMode = -1;
  let lastTone = -1;
  const pick = (n: number, last: number) => {
    let k = Math.floor(r() * n);
    if (k === last) k = (k + 1 + Math.floor(r() * (n - 1))) % n;
    return k;
  };
  const lay = items.map(() => {
    const k = (lastKind = pick(kinds.length, lastKind));
    const m = (lastMode = pick(modes.length, lastMode));
    const kind = kinds[k]!;
    // stamps and cards are pale, so their ink reads; the rest take any colour
    const cw = Math.round((m === 0 ? 92 : 62) + r() * (m === 0 ? 8 : 34));
    const tn = kind === 'stamp' ? 0 : kind === 'card' ? [0, 3, 6][Math.floor(r() * 3)]! : (lastTone = pick(tones.length, lastTone));
    return {
      kind,
      mode: modes[m]!,
      tone: tones[tn]!,
      style: {
        '--cw': `${cw}%`,
        '--cr': `${((r() * 2 - 1) * 4.2).toFixed(2)}deg`,
        '--cy': `${Math.round(-18 + r() * 52)}px`,
        '--cx': `${Math.round(r() * (100 - cw))}%`,
        '--pw': `${Math.round(m === 0 ? 36 + r() * 12 : m === 1 ? 90 + r() * 60 : 64 + r() * 36)}${m === 1 ? 'px' : '%'}`,
        '--pr': `${((r() * 2 - 1) * 9).toFixed(1)}deg`,
        '--fs': `${(13.5 + r() * 4).toFixed(1)}px`,
      } as CSSProperties,
    };
  });
  return (
    <div className="ix-cat">
      <Field seed={1501} tone="cobalt" className="ix-cat-head">
        <h3 className="ix-gloock">{t('home.max.catTitle', { defaultValue: 'The cabinet, item by item' })}</h3>
        <p>{t('home.max.catLede', { defaultValue: 'Colours are ours. The pictures were recoloured, cut out and torn for this page.' })}</p>
      </Field>
      <ul className="ix-cat-list">
        {items.map(([pic, text], i) => {
          const { kind, mode, tone, style } = lay[i]!;
          const seed = 1510 + i;
          const clip =
            kind === 'tag'
              ? tagCss(seed)
              : kind === 'balloon'
                ? polygonCss({ seed, roughness: 0.12, spikes: 0.03 })
                : jitterPolygonCss({ seed, tear: kind === 'torn' ? 4.5 : 1.6, perSide: kind === 'torn' ? 26 : 14 });
          const img = (
            <img
              src={pic.src}
              srcSet={pic.srcSet}
              sizes={mode === 'over' ? '150px' : '(min-width: 900px) 240px, 50vw'}
              width={pic.w}
              height={pic.h}
              alt=""
              loading="lazy"
              decoding="async"
              suppressHydrationWarning
              style={pic.cut ? undefined : { clipPath: mode === 'over' ? polygonCss({ seed: seed + 30, roughness: 0.18, spikes: 0.05 }) : jitterPolygonCss({ seed: seed + 30, tear: 3.5, perSide: 18 }) }}
            />
          );
          return (
            <li key={i} className={`ix-ci ix-ci-${kind} ix-cm-${mode}${i % 2 ? ' ix-ci-odd' : ''}`} style={style}>
              {mode !== 'over' ? (
                <span className="ix-ci-pic" aria-hidden="true">
                  {img}
                </span>
              ) : null}
              <div className={`ix-field ix-ci-slip ix-t-${tone} ix-pp${i % 4}${kind === 'tag' ? ' ix-tag' : ''}`}>
                <span className={`ix-field-bg${kind === 'tag' ? ' ix-tag-bg' : ''}`} aria-hidden="true" style={{ clipPath: clip }} />
                {kind === 'tag' ? <span className="ix-tag-hole" aria-hidden="true" style={{ clipPath: polygonCss({ seed: seed + 60, roughness: 0.2, spikes: 0.04 }) }} /> : null}
                {kind === 'balloon' ? <span className="ix-tail" aria-hidden="true" style={{ clipPath: tailCss(seed + 90) }} /> : null}
                {kind === 'stamp' ? <StampFrame seed={seed + 120} /> : null}
                {mode === 'over' ? (
                  <span className="ix-ci-cut" aria-hidden="true">
                    {img}
                  </span>
                ) : null}
                <span className="ix-ci-text">{text}</span>
              </div>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

// ── the close ─────────────────────────────────────────────────────────

function Close({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const line = t('home.closingLine', { defaultValue: 'Two seatings a night. Twenty-two chairs. The candle is already lit.' });
  return (
    <section className="rp-close ix-close ix-torn" aria-labelledby="rp-close" style={{ clipPath: tornTop(1805) }}>
      <Ground pic={PICS.gLedger} seed={1761} place={{ x: '-6%', y: '-2%', w: '48%', h: '106%', xm: '-10%', ym: '0%', wm: '120%', hm: '40%' }} />
      <Ground pic={PICS.seaweed} seed={1762} place={{ x: '40%', y: '-2%', w: '50%', h: '58%', xm: '-10%', ym: '36%', wm: '120%', hm: '34%' }} />
      <Ground pic={PICS.bass} seed={1763} place={{ x: '52%', y: '52%', w: '54%', h: '52%', xm: '-10%', ym: '70%', wm: '120%', hm: '32%' }} />
      <Blob id="close" seed={1616} rough={0.3} spikes={0.07} speed={0.08} className="ix-bg ix-bg-close" register={register} />
      <Lip seed={1615} tone="pink" />
      <Cut pic={PICS.stag} className="ix-c-seam ix-c-seam-close" seed={1614} depth={5} sizes="140px" />
      <Cut pic={PICS.market} className="ix-c-closemarket" seed={1613} depth={3} sizes="(min-width: 900px) 19vw, 40vw" />
      <Cut pic={PICS.wave} className="ix-c-wave2" seed={1617} depth={1} sizes="(min-width: 900px) 50vw, 100vw" rough={0.26} />
      <Cut pic={PICS.tortoise} seed={1764} depth={4} sizes="160px" place={{ x: '84%', y: '8%', w: 'clamp(90px, 11vw, 160px)', xm: '74%', ym: '2%', r: 16, z: 2 }} />
      <Shape kind="ribbon" seed={1765} ink="tang" place={{ x: '-4%', y: '30%', w: '70%', h: '12%', xm: '-6%', ym: '18%', wm: '112%', hm: '5%' }} />
      <Shape kind="star" seed={1766} ink="teal" place={{ x: '56%', y: '40%', w: 'clamp(140px, 18vw, 260px)', h: 'clamp(140px, 18vw, 260px)', xm: '60%', ym: '56%' }} />
      <Letters seed={1618} className="ix-letters ix-letters-close" />
      <Field seed={1619} tone="chart" className="ix-close-field">
        <Tape seed={1621} ink="violet" at="s" />
        <Cut pic={PICS.candlestick} className="ix-fore ix-fore-te" seed={1622} depth={6} sizes="100px" />
        <p id="rp-close" className="rp-close-line ix-gloock">
          <span className="ix-sr">{line}</span>
          <Ransom text={line} seed={1623} />
          <Mark n={16} />
        </p>
        <p className="rp-close-body">
          {t('home.closingBody', { defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.' })}
          <Mark n={17} />
        </p>
        <Link to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid ix-btn">
          <span className="ix-btn-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 1620, roughness: 0.15, spikes: 0.04 }) }} />
          <span className="ix-btn-label">{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
        </Link>
        <p className="ix-pics-note">
          {t('home.max.picsNote', { defaultValue: 'About the pictures' })}
          <Mark n={18} />
        </p>
      </Field>
    </section>
  );
}

export function HomePage() {
  const root = useRef<HTMLDivElement>(null);
  const boil = useBoilWorker(useMotionTier());
  const { register } = useCabinetMotion(root, boil !== null);
  return (
    <BoilContext.Provider value={boil}>
    <div ref={root} className="rp-page rp-p-index ix">
      <Scene register={register} />
      <Ticker />
      <div className="ix-spread ix-torn" style={{ clipPath: tornTop(1800) }}>
        <Lip seed={512} tone="verm" />
        <Premise register={register} />
        <Almanac register={register} />
      </div>
      <Rail register={register} />
      <Figures register={register} />
      <Doors register={register} />
      <Close register={register} />
      <Footnotes register={register} />
    </div>
    </BoilContext.Provider>
  );
}
