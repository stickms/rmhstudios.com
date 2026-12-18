/**
 * The house: a crane rail you ride sideways, and a scrapbook of the decades (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "House"). Sixty-three years on one slab,
 * each date a load hung from the hook; beside every date what else happened that year in Göteborg and in the world,
 * on every load a scrapbook caption and a ticket stub, and around them cut-outs from unrelated worlds (foundries and
 * steel mills, the space race, period adverts and posters, newspapers and timetables, Göteborg postcards, museum
 * curios). The palette shifts by decade as you ride: sixties orange and avocado, seventies brown and mustard, nineties
 * teal and purple, now electric.
 *
 * On a wide screen with motion allowed the page is a tall block with a sticky stage; vertical scroll rides the rail
 * (a CSS scroll-driven animation moves the track along X and pauses on each load; the same timeline floods the stage
 * in each bay's colour and lands one scrapbook cut-out on the pile per stop; where the browser lacks scroll timelines
 * a passive scroll listener drives the same keyframes). The arrow buttons and the Left and Right keys step bay to bay
 * by scrolling the page to that bay, and focus moving into a bay scrolls it into view. Each plate swings on its cable
 * with scroll speed (a damped spring) and flutters like paper; the years lean into the scroll. All of that runs in the
 * page's one `useLiveLoop`, idle when unseen and stopped under Still.
 *
 * Below 900px, under Still and without script the rail lies down into a stacked list: a rail down the side, each load
 * a dated plate with its clippings, the section drawing as two photographs side by side. Server HTML is the whole
 * list, every new fact included.
 */
import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { RrLink } from './shared';
import { prefersReducedMotion } from './motion/prefers';
import { useLiveLoop } from './motion/useLiveLoop';
import { BoilContext, useBoil, useBoilItem, useBoilWorker } from './motion/useBoil';
import { polygonPoints, type BoilSpec } from './motion/boil-geometry';
import { motionStill } from '@/lib/appearance/prefs';
import {
  arrowPath,
  blobPath,
  boltPath,
  jitterPolygonCss,
  polygonCss,
  ribbonPath,
  rng,
  scribblePath,
  splatPath,
  starburstCss,
  starburstPath,
  tapeCss,
  tornRectPath,
  wobbleLine,
} from '@/lib/rebar-rutabaga/organic';
import { keptNotes, PICS, picCaptions, PILE, yearNotes } from './house-notes';
import type { Decade, HousePic, PicKey } from './house-notes';

/** Spring constants of the swinging plate: stiffness and damping, per second; the largest swing in degrees. */
export const SWING = { k: 38, c: 5.5, maxDeg: 7 } as const;

/** One integration step of the plate: angle and angular velocity towards `target` degrees. Pure, so a test holds it. */
export function swingStep(a: number, w: number, target: number, dt: number): { a: number; w: number } {
  const acc = SWING.k * (target - a) - SWING.c * w;
  const w2 = w + acc * dt;
  return { a: a + w2 * dt, w: w2 };
}

/** The angle a given scroll speed (px per second) pulls the plate to, clamped to ±maxDeg. */
export function targetAngle(pxPerSec: number): number {
  return Math.max(-SWING.maxDeg, Math.min(SWING.maxDeg, -pxPerSec * 0.0042));
}

/**
 * The paper flutter of plate `i` at clock `t` seconds while the page scrolls at `pxPerSec`: two detuned sines, a
 * half-degree breath at rest that grows to a degree and a half with speed. Pure, so a test holds its bounds.
 */
export function flutterAngle(t: number, i: number, pxPerSec: number): number {
  const amp = 0.5 + Math.min(1, Math.abs(pxPerSec) / 2500);
  return amp * (0.6 * Math.sin(t * 2.3 + i * 1.7) + 0.4 * Math.sin(t * 5.1 + i * 0.9));
}

const PIC = '/rebar-rutabaga/collage/house';
const PIN = '(min-width: 900px)';

/** The bays of the rail, in order: the number of stops the ride makes. */
const BAYS = 15;

/* ── shapes ───────────────────────────────────────────────────────────────
   Every outline on the page comes from lib/rebar-rutabaga/organic.ts. The lumps and torn sheets are written once,
   as custom properties on the page root, and each element names one: stretched to a different box at a different
   turn, no two read alike. `--l<n>` and `--m<n>` are one lump at two moments of its boil (the full tier morphs
   between them); `--t<n>` is a torn sheet for a text field (bites at most 1.6 per cent deep, so no word is cut). */

const LUMPS = 12;
const TORNS = 10;
const SEAMS = 6;
/** How far, in px, a bay's torn top bites down into it; the bay before shows through the bites (stacked list only). */
const SEAM_DEPTH = 26;
/** Outlines for the pieces of each bay's ground, shared round the bays so no neighbours cut alike. */
const GROUND_SHAPES = 8;

/** One piece of a bay's ground: where it lies in the bay (per cent of the bay), how it leans, which outline cuts it
 * and which part of the picture shows. Inline offsets are logical, so Arabic mirrors them. */
export interface GroundPiece {
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  shape: number;
  pos: string;
  flip: boolean;
}

/** The ground of a bay as a collage of three pieces, never a full-bleed rectangle: a large torn sheet of the bay's own
 * picture leaning off one side at the top, a lump of the same picture flipped and cropped elsewhere lower down, and a
 * sheet of the next stop's picture hanging off the other side at the foot. Widths, heights, offsets and leans are
 * drawn from the bay's seed, so no two bays repeat and none sits square on the bay's edges. */
export function groundPieces(seed: number): GroundPiece[] {
  const r = rng(seed * 7 + 3);
  const lean = (most = 5.8) => {
    const a = 1.8 + r() * (most - 1.8);
    return Math.round((r() < 0.5 ? -a : a) * 10) / 10;
  };
  const side = r() < 0.5;
  const w0 = 92 + r() * 30;
  const w1 = 74 + r() * 30;
  const w2 = 66 + r() * 26;
  const h0 = 70 + r() * 14;
  const h1 = 58 + r() * 14;
  const h2 = 50 + r() * 14;
  const pieces: GroundPiece[] = [
    // the top sheet shows its picture's lower part: most of these pictures keep a plain sky at the top
    { x: side ? -4 - r() * 16 : 100 - w0 + 4 + r() * 16, y: -12 + r() * 4, w: w0, h: h0, rot: lean(3.4), shape: 0, pos: `${Math.round(r() * 100)}% ${Math.round(85 + r() * 15)}%`, flip: false },
    // the lump lies low on the side the foot sheet leaves open
    { x: side ? -12 + r() * 14 : 100 - w2 - 2 + r() * 14, y: 40 + r() * 12, w: w2, h: h2, rot: lean(), shape: 1, pos: `${Math.round(r() * 100)}% ${Math.round(r() * 100)}%`, flip: true },
    { x: side ? 100 - w1 + 4 + r() * 16 : -4 - r() * 16, y: 100 - h1 + 1 + r() * 7, w: w1, h: h1, rot: lean(), shape: 2, pos: `${Math.round(r() * 100)}% ${Math.round(r() * 100)}%`, flip: r() < 0.4 },
  ];
  // pieces 0 and 2 take torn sheets (even outlines), piece 1 a lump (odd); each bay starts at a different pair
  const k = seed % (GROUND_SHAPES / 2);
  const shapes = [2 * k, 2 * k + 1, (2 * k + 4) % GROUND_SHAPES];
  return pieces.map((p, j) => ({
    ...p,
    x: Math.round(p.x * 10) / 10,
    y: Math.round(p.y * 10) / 10,
    w: Math.round(p.w * 10) / 10,
    h: Math.round(p.h * 10) / 10,
    shape: shapes[j]!,
  }));
}

/** The clip of a bay in the stacked list: a torn top edge (bites up to SEAM_DEPTH px, some wide, some sharp), straight
 * sides, and a bottom that the next bay's torn top covers. Built from the same seeded randomness as the torn sheets. */
function seamCss(seed: number): string {
  const r = rng(seed);
  const pts: string[] = [];
  for (let x = 0; x < 100; x += 0.8 + r() * 2.6) {
    const y = r() < 0.18 ? SEAM_DEPTH * (0.75 + r() * 0.25) : SEAM_DEPTH * r() * 0.6;
    pts.push(`${x.toFixed(1)}% ${y.toFixed(1)}px`);
  }
  pts.push(`100% ${(SEAM_DEPTH * r() * 0.5).toFixed(1)}px`, '100% 100%', '0% 100%');
  return `polygon(${pts.join(', ')})`;
}
const SHAPES: CSSProperties = (() => {
  const out: Record<string, string> = {};
  for (let i = 0; i < LUMPS; i++) {
    out[`--l${i}`] = polygonCss({ seed: 7300 + i * 13, points: 96, roughness: 0.22, spikes: 0.09 });
    out[`--m${i}`] = polygonCss({ seed: 7300 + i * 13, points: 96, roughness: 0.22, spikes: 0.09, t: 0.9 });
  }
  for (let i = 0; i < TORNS; i++) out[`--t${i}`] = jitterPolygonCss({ seed: 7500 + i * 7, tear: 1.6, perSide: 18 });
  for (let i = 0; i < SEAMS; i++) out[`--s${i}`] = seamCss(7550 + i * 11);
  for (let i = 0; i < 3; i++) out[`--sb${i}`] = starburstCss({ seed: 7600 + i * 9, rays: 13 + i * 3, inner: 0.8, jitter: 0.12 });
  for (let i = 0; i < 4; i++) out[`--tp${i}`] = tapeCss({ seed: 7650 + i * 5 });
  // the ground pieces: torn sheets with deep bites (even) and broad lumps (odd), and the ride's lapped edge
  for (let i = 0; i < GROUND_SHAPES; i++)
    out[`--gs${i}`] =
      i % 2 === 0
        ? jitterPolygonCss({ seed: 7700 + i * 17, tear: 3.5 + (i % 3) * 1.4, perSide: 15 })
        : polygonCss({ seed: 7700 + i * 17, points: 96, roughness: 0.16, spikes: 0.05 }).replace(/(\d+(?:\.\d+)?)% (\d+(?:\.\d+)?)%/g, (_, x: string, y: string) => `${(50 + (+x - 50) * 1.18).toFixed(1)}% ${(50 + (+y - 50) * 1.18).toFixed(1)}%`);
  out['--glap'] = jitterPolygonCss({ seed: 7790, tear: 2.4, perSide: 15 });
  return out as CSSProperties;
})();

const torn = (i: number): CSSProperties => ({ clipPath: `var(--t${i % TORNS})` });

/** One stretch of rail: two wobbling flanges and a web of bent ribs, each rib its own slant and spacing. `upright`
 * draws it down the side (x and y swapped) for the stacked list. */
function railPath(seed: number, len: number, upright = false): string {
  const r = rng(seed);
  const pt = (a: number, b: number) => (upright ? `${b.toFixed(1)} ${a.toFixed(1)}` : `${a.toFixed(1)} ${b.toFixed(1)}`);
  // A flange is a hand-cut steel edge: a slow sag plus a kink at every few units, so no stretch of it is straight.
  const flange = (s: number, at: number) => {
    const q = rng(s);
    const phase = q() * 6.28;
    let d = '';
    for (let a = 0; a <= len; a += 5 + q() * 9) {
      const b = at + 2.2 * Math.sin(a * 0.011 + phase) + (q() - 0.5) * 2.6;
      d += `${d ? 'L' : 'M'}${pt(Math.min(a, len), b)}`;
    }
    return d;
  };
  // Ribs lean either way at their own angle and spacing, and each bends once where it crosses the web.
  let ribs = '';
  for (let a = 4 + r() * 8; a < len - 12; a += 8 + r() * 14) {
    const lean = (r() - 0.5) * 22;
    const top = 3 + r() * 3;
    const foot = 18 + r() * 3;
    const bend = (r() - 0.5) * 7;
    ribs += `M${pt(a, top)}L${pt(a + lean / 2 + bend, 12 + (r() - 0.5) * 4)}L${pt(a + lean, foot)}`;
  }
  return flange(seed, 4) + flange(seed + 1, 20) + ribs;
}

/** A trolley on the rail: a torn steel box and two lumpy wheels. Three of them, so neighbours differ. */
const TROLLEYS = [0, 1, 2].map((k) => ({
  box: tornRectPath({ seed: 7600 + k, w: 44, h: 36, tear: 2.4, perSide: 40 }),
  wheels: blobPath({ seed: 7610 + k, cx: 10, cy: 38, r: 6, roughness: 0.42, spikes: 0.22 }) + blobPath({ seed: 7620 + k, cx: 34, cy: 38, r: 6, roughness: 0.42, spikes: 0.22 }),
}));

/** An arrow drawn by hand: a wobbling shaft and a bent head. */
const ARROW = wobbleLine({ seed: 7700, x1: 2, y1: 12, x2: 44, y2: 12, amp: 2.2 }) + 'M34 4L40 8L45 12L39 16L33 21';

/* ── pieces ───────────────────────────────────────────────────────────── */

function Rail({ seed }: { seed: number }) {
  return (
    <>
      <svg className="rph-rail rph-rail-h" viewBox="0 0 1000 24" preserveAspectRatio="none" aria-hidden="true" focusable="false">
        <path d={railPath(seed, 1000)} />
      </svg>
      <svg className="rph-rail rph-rail-v" viewBox="0 0 24 1000" preserveAspectRatio="none" aria-hidden="true" focusable="false">
        <path d={railPath(seed + 50, 1000, true)} />
      </svg>
    </>
  );
}

function Trolley({ k }: { k: number }) {
  const tr = TROLLEYS[k % 3]!;
  return (
    // the jiggle on the HTML span, the rest walk on the svg: Chrome cannot run both on one svg off the main thread
    <span className="rp-trolley" aria-hidden="true">
      <svg viewBox="-2 -2 48 50" focusable="false">
        <path className="rph-trolley-box" d={tr.box} />
        <path className="rph-trolley-wheels" d={tr.wheels} />
      </svg>
    </span>
  );
}

/**
 * The morphing field's shape, colour and paper as its `::before` has them: the two outlines it eases between, how long
 * one way takes, and how far into its run it is (so the worker carries on from the same outline).
 */
function morphSpec(host: HTMLElement): BoilSpec | null {
  const own = getComputedStyle(host);
  const a = polygonPoints(own.getPropertyValue('--la'));
  const b = polygonPoints(own.getPropertyValue('--lb'));
  const before = getComputedStyle(host, '::before');
  const period = parseFloat(before.animationDuration);
  if (!a || !b || a.length !== b.length || !(period > 0) || before.animationName !== 'rph-morph') return null;
  const url = /url\(["']?([^"')]+)["']?\)/.exec(before.backgroundImage)?.[1];
  const run = host.getAnimations({ subtree: true }).find((x) => (x.effect as KeyframeEffect | null)?.pseudoElement === '::before');
  return {
    shape: { kind: 'morph', a, b, period, start: Number(run?.currentTime ?? 0) / 1000 },
    margin: 0,
    fill: before.backgroundColor,
    fps: 30,
    paper: url ? { url, op: 'multiply', fit: 'cover' } : undefined,
  };
}

/** A colour field behind a bay: one of the shared lumps, stretched, turned and drifting. */
function Blob({ n, ink, at }: { n: number; ink: 1 | 2 | 3; at: readonly [number, number, number, number, number] }) {
  const [x, y, w, h, rot] = at;
  // The first field of each bay morphs between two outlines (full tier). As a CSS clip-path animation that redrew its
  // paper scan every frame, on the main thread in this page; the page's boil worker draws it instead, 30 times a second.
  const boil = useBoil();
  const host = useRef<HTMLSpanElement>(null);
  const box = useRef<HTMLSpanElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const morphs = ink === 1 && boil !== null;
  useBoilItem(morphs ? boil : null, box, canvas, host, morphSpec);
  return (
    <span
      ref={host}
      className={`rph-blob rr-boil-host rph-ink${ink}`}
      aria-hidden="true"
      style={
        {
          '--la': `var(--l${n % LUMPS})`,
          '--lb': `var(--m${n % LUMPS})`,
          insetInlineStart: `${x}%`,
          insetBlockStart: `${y}%`,
          inlineSize: `${w}%`,
          blockSize: `${h}%`,
          '--rot': `${rot}deg`,
          '--dur': `${9 + (n % 5) * 2.3}s`,
        } as CSSProperties
      }
    >
      {morphs && (
        <span ref={box} className="rr-boil rr-boil-fill rr-skip">
          <canvas ref={canvas} />
        </span>
      )}
    </span>
  );
}

/** Three blobs for a bay, placed from the bay's seed. */
function Blobs({ seed }: { seed: number }) {
  const r = rng(seed);
  const at = (x0: number, y0: number, sw: number, sh: number) =>
    [Math.round(x0 + r() * 14), Math.round(y0 + r() * 14), Math.round(sw + r() * 20), Math.round(sh + r() * 20), Math.round(r() * 80 - 40)] as const;
  return (
    <>
      <Blob n={seed} ink={1} at={at(-14, -10, 70, 70)} />
      <Blob n={seed + 5} ink={2} at={at(40, 30, 60, 70)} />
      <Blob n={seed + 9} ink={3} at={at(10, 52, 44, 50)} />
    </>
  );
}

function Img({ pic, sizes, eager = false, className }: { pic: HousePic; sizes: string; eager?: boolean; className?: string }) {
  return (
    <img
      className={className}
      src={`${PIC}/${pic.id}-${pic.w}.webp`}
      srcSet={`${PIC}/${pic.id}-${pic.w}.webp ${pic.w}w, ${PIC}/${pic.id}-${pic.big}.webp ${pic.big}w`}
      sizes={sizes}
      width={pic.w}
      height={pic.h}
      alt=""
      loading={eager ? undefined : 'lazy'}
      decoding="async"
      suppressHydrationWarning
    />
  );
}

/** A decorative cut-out: drifts at rest, flies in with scroll in the stacked list. `slot` places it. */
function Cut({ k, slot, n, eager = false }: { k: PicKey; slot: string; n: number; eager?: boolean }) {
  const pic = PICS[k];
  return (
    <span
      className={`rph-cut rph-slot-${slot}${pic.cut ? ' rph-free' : ''}`}
      aria-hidden="true"
      style={{ '--la': `var(--l${(n * 5) % LUMPS})`, '--r': `${((n * 37) % 30) - 15}deg`, '--bob': `${5 + (n % 4) * 1.7}s`, '--fx': `${(n % 2 ? 1 : -1) * (60 + (n % 3) * 40)}px` } as CSSProperties}
    >
      <Img pic={pic} sizes="(max-width: 899px) 40vw, 240px" eager={eager} />
    </span>
  );
}

/** The picture a load's scrapbook caption names, with the caption on its own torn field. */
function Pinned({ k, n, caption, eager = false }: { k: PicKey; n: number; caption: string; eager?: boolean }) {
  const pic = PICS[k];
  return (
    <figure className={`rph-pinned${pic.cut ? ' rph-free' : ''}`} style={{ '--la': `var(--l${(n * 7 + 3) % LUMPS})`, '--r': `${((n * 23) % 14) - 7}deg` } as CSSProperties}>
      <span className="rph-pinned-pic">
        <Img pic={pic} sizes="(max-width: 899px) 55vw, 260px" eager={eager} />
      </span>
      <figcaption className="rph-cap" style={torn(n + 3)}>
        {caption}
      </figcaption>
    </figure>
  );
}

/** A year: read whole by a screen reader, drawn as digits that scatter and come back with scroll. */
function Year({ year, className = '' }: { year: string; className?: string }) {
  return (
    <span className={`rph-year ${className}`}>
      <span className="rph-sr">
        <bdi>{year}</bdi>
      </span>
      <span className="rph-digits" aria-hidden="true">
        {Array.from(year).map((d, i) => (
          <span key={i} style={{ '--i': i } as CSSProperties}>
            {d}
          </span>
        ))}
      </span>
    </span>
  );
}

/** The hall in two states: the foundry's years under, the dining room over, split at `wipe` (percent) by a torn edge. */
function HallWipe({ wipe, then, now, thenAlt, nowAlt }: { wipe: number; then: string; now: string; thenAlt: string; nowAlt: string }) {
  return (
    <div className="rp-wipe-img" style={{ '--wipe': `${wipe}%`, '--wclip': WIPE_CLIP_LTR, '--wclip-rtl': WIPE_CLIP_RTL, '--wseam': WIPE_SEAM_LTR, '--wseam-rtl': WIPE_SEAM_RTL } as CSSProperties}>
      <img className="rp-wipe-then" src={then} width={1600} height={1000} alt={thenAlt} loading="lazy" decoding="async" suppressHydrationWarning />
      <img className="rp-wipe-now" src={now} width={1600} height={1000} alt={nowAlt} loading="lazy" decoding="async" suppressHydrationWarning />
      <span className="rp-wipe-seam" aria-hidden="true" />
    </div>
  );
}

/** The torn edge of the hall wipe: one set of bites, used for the clip of the dining room that follows the slider
 * (a polygon whose x is `--wipe`) and for the lemon seam drawn along it, so the seam sits exactly on the tear. */
const WIPE_JIT = (() => {
  const r = rng(7801);
  return Array.from({ length: 41 }, () => (r() - 0.5) * 3.2 + (r() < 0.15 ? (r() - 0.5) * 3 : 0));
})();
const wipeEdge = (rtl: boolean, px: number) =>
  WIPE_JIT.map((j, i) => `calc(${rtl ? '100% - ' : ''}var(--wipe, 50%) + ${j.toFixed(2)}% + ${px}px) ${((i / 40) * 100).toFixed(1)}%`);
const WIPE_CLIP_LTR = `polygon(${[...wipeEdge(false, 0), '101% 100%', '101% 0%'].join(', ')})`;
const WIPE_CLIP_RTL = `polygon(${[...wipeEdge(true, 0), '-1% 100%', '-1% 0%'].join(', ')})`;
const seamClip = (rtl: boolean) => `polygon(${[...wipeEdge(rtl, -3), ...wipeEdge(rtl, 3).reverse()].join(', ')})`;
const WIPE_SEAM_LTR = seamClip(false);
const WIPE_SEAM_RTL = seamClip(true);

/* ── second pass: layers, papers and text treatments ─────────────────── */

/** The paper, cloth or ledger scan behind a slip (a class in the sheet; each is a light toned picture). */
type Paper = 'ledger' | 'textile' | 'sampler' | 'music' | 'muster' | 'weave';
const PAPERS: readonly Paper[] = ['ledger', 'textile', 'sampler', 'music', 'muster', 'weave'];
const paper = (i: number): string => `rph-pp-${PAPERS[((i % PAPERS.length) + PAPERS.length) % PAPERS.length]}`;

/** Shapes beyond the blob and the torn sheet, each built once from the organic module's straight steps. */
const SPLATS = [0, 1, 2].map((k) => splatPath({ seed: 8100 + k * 7, cx: 100, cy: 60, r: 34, fingers: 6 + k }));
const BURSTS = [0, 1, 2].map((k) => starburstPath({ seed: 8200 + k * 5, cx: 60, cy: 60, r: 58, rays: 11 + k * 2, inner: 0.62 }));
const BOLTS = [0, 1].map((k) => boltPath({ seed: 8300 + k, x1: 6, y1: 10, x2: 194, y2: 30, w: 6, teeth: 6 }));
const RIBBONS = [0, 1, 2].map((k) => ribbonPath({ seed: 8400 + k, x1: 8, y1: 30, x2: 352, y2: 30, w: 30, amp: 8 }));
const RIBBON_LINES = [0, 1, 2].map((k) => wobbleLine({ seed: 8400 + k, x1: 14, y1: 37, x2: 346, y2: 37, amp: 6, step: 10 }));
const SCRIBBLES = [0, 1].map((k) => scribblePath({ seed: 8500 + k, x: 4, y: 4, w: 152, h: 52, loops: 8 }));
const NOTE_ARROW = arrowPath({ seed: 8600, x1: 8, y1: 12, x2: 150, y2: 62, w: 5, head: 2.6 });
const STAMP_RINGS = [0, 1, 2].map((k) => tornRectPath({ seed: 8700 + k, w: 200, h: 60, tear: 3.2, perSide: 30 }));
const CARD_RULE = wobbleLine({ seed: 8800, x1: 0, y1: 4, x2: 400, y2: 4, amp: 1.6, step: 10 });
/** A luggage tag: notched at the end the string goes through, its long edges torn; the text sits clear of the notch. */
const TAGS = [0, 1, 2].map((k) => {
  const r = rng(8830 + k);
  const top: string[] = [];
  const bot: string[] = [];
  for (let x = 12; x <= 100; x += 4 + r() * 4) {
    top.push(`${Math.min(100, x).toFixed(1)}% ${(r() * 5).toFixed(1)}%`);
    bot.unshift(`${Math.min(100, x).toFixed(1)}% ${(95 + r() * 5).toFixed(1)}%`);
  }
  return `polygon(0% 26%, ${top.join(', ')}, 100% 50%, ${bot.join(', ')}, 0% 74%)`;
});
const TAG_STRING = wobbleLine({ seed: 8810, x1: 4, y1: 4, x2: 60, y2: 30, amp: 4, step: 4 });
const TAG_HOLE = blobPath({ seed: 8820, cx: 8, cy: 8, r: 5, roughness: 0.4, spikes: 0.2 });
/** A sticker pressed on each balloon's corner, a picture from another world than the stop's own. */
const STICKERS: readonly PicKey[] = ['bean', 'ace', 'tradeCard2', 'playingCards', 'brideCover', 'sailor', 'spacewalk'];

const BALLOONS = [0, 1, 2].map((k) => {
  // a lumpy balloon over most of the box, and a bent tail out of its lower edge
  const body = blobPath({ seed: 8900 + k * 3, cx: 200, cy: 96, r: 108, aspect: 1.96, roughness: 0.12, spikes: 0.03 });
  const tx = 70 + k * 40;
  return `${body}M${tx} 176L${tx - 30} 236L${tx + 30} 190Z`;
});

/** A stop's three layers: a large toned picture under everything, the colour lumps (each a cloth or paper scan
 * tinted into the decade), and the rail. Foreground cut-outs straddle the seam into the stop above. */
function Bay({
  className,
  children,
  trolley = true,
  decade,
  seed,
  ground,
  bg,
  fg = [],
}: {
  className?: string;
  children: ReactNode;
  trolley?: boolean;
  decade: Decade;
  seed: number;
  ground: string;
  bg: PicKey;
  fg?: readonly PicKey[];
}) {
  // the third piece is the next stop's picture (the first stop's for the last), fetched by that stop anyway; the
  // stops on the first screen keep to their own, so the first screen gains no bytes
  const eager = seed < 12;
  const next = eager ? bg : BGS[(BGS.indexOf(bg) + 1) % BGS.length]!;
  return (
    <div role="listitem" className={`rp-bay rph-${decade} ${className ?? ''}`} style={{ '--g': ground, '--seam': `var(--s${seed % SEAMS})` } as CSSProperties}>
      <span className="rph-ground" aria-hidden="true">
        {groundPieces(seed).map((g, j) => {
          const p = PICS[j === 2 ? next : bg];
          return (
            <img
              key={j}
              className={`rph-bg${g.flip ? ' rph-bg-flip' : ''}`}
              style={
                {
                  insetInlineStart: `${g.x}%`,
                  insetBlockStart: `${g.y}%`,
                  inlineSize: `${g.w}%`,
                  blockSize: `${g.h}%`,
                  objectPosition: g.pos,
                  '--gr': `${g.rot}deg`,
                  '--gc': `var(--gs${g.shape})`,
                } as CSSProperties
              }
              src={`${PIC}/${p.id}-${p.w}.webp`}
              srcSet={`${PIC}/${p.id}-${p.w}.webp ${p.w}w, ${PIC}/${p.id}-${p.big}.webp ${p.big}w`}
              sizes="(max-width: 899px) 100vw, 66vw"
              width={p.w}
              height={p.h}
              alt=""
              loading={eager ? undefined : 'lazy'}
              decoding="async"
              suppressHydrationWarning
            />
          );
        })}
        <Blobs seed={seed} />
      </span>
      <Rail seed={seed * 31} />
      {trolley ? <Trolley k={seed} /> : null}
      {fg.map((k, j) => (
        <span key={k} className={`rph-fg rph-fg-${j}`} aria-hidden="true" style={{ '--r': `${((seed * 29 + j * 47) % 40) - 20}deg` } as CSSProperties}>
          <Img pic={PICS[k]} sizes="(max-width: 899px) 30vw, 150px" />
        </span>
      ))}
      {children}
    </div>
  );
}

/** A middle picture beside the text: masked into a lump or a burst (never the same as its neighbour), taped down. */
function Mid({ k, n, slot = 'd', burst = false }: { k: PicKey; n: number; slot?: string; burst?: boolean }) {
  const pic = PICS[k];
  return (
    <span
      className={`rph-mid rph-slot-${slot}${burst ? ' rph-mid-burst' : ''}`}
      aria-hidden="true"
      style={{ '--la': burst ? `var(--sb${n % 3})` : `var(--l${(n * 7 + 5) % LUMPS})`, '--r': `${((n * 31) % 22) - 11}deg`, '--tp': `var(--tp${n % 4})` } as CSSProperties}
    >
      <Img pic={pic} sizes="(max-width: 899px) 45vw, 220px" />
      <span className="rph-tape" />
    </span>
  );
}

/** A heading set as a ransom note: each word cut from a different paper in a different face. Words, order and the
 * key are the title's own; the spaces between them stay, so it reads and selects as one line. */
function Ransom({ text }: { text: string }) {
  const words = text.split(/\s+/).filter(Boolean);
  return (
    <>
      {words.map((w, i) => (
        <span key={i} className={`rph-rn rph-rn-${i % 6}`} style={torn(i + 2)}>
          {w}
          {i < words.length - 1 ? ' ' : ''}
        </span>
      ))}
    </>
  );
}

/** The decade's name run along a ribbon (SVG text on a wobbling path; the text stays text, selectable and read). */
function DecadeRibbon({ id, n, name }: { id: string; n: number; name: string }) {
  return (
    // The path runs left to right; in an rtl page text on it would start at the path's far end and fall off it.
    <svg className="rph-decade" viewBox="0 0 360 60" focusable="false" direction="ltr">
      <path className="rph-ribbon" d={RIBBONS[n % 3]} aria-hidden="true" />
      <path id={id} d={RIBBON_LINES[n % 3]} fill="none" />
      <text className="rph-decade-t" textLength="318" lengthAdjust="spacingAndGlyphs">
        <textPath href={`#${id}`}>{name}</textPath>
      </text>
    </svg>
  );
}

function Load({ img, children, n, first, stub, stubNo, tag }: { img?: string; children: ReactNode; n: number; first?: boolean; stub: string; stubNo: string; tag?: string }) {
  return (
    <div className="rp-load" style={{ '--n': n } as CSSProperties}>
      <svg className="rp-cable" viewBox="0 0 10 84" preserveAspectRatio="none" aria-hidden="true" focusable="false">
        <path d={CABLES[n % CABLES.length]} />
      </svg>
      <div className={`rp-plate ${paper(n)}`} style={torn(n)}>
        {img ? (
          <img className="rp-plate-img" src={img} width={800} height={800} alt="" loading={first ? 'eager' : 'lazy'} decoding="async" suppressHydrationWarning />
        ) : null}
        {tag ? (
          <p className="rp-tag rph-stamp">
            <svg className="rph-stamp-ring" viewBox="-4 -4 208 68" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path d={STAMP_RINGS[n % 3]} />
            </svg>
            {tag}
          </p>
        ) : null}
        {children}
      </div>
      <p className="rph-stub" style={{ clipPath: TAGS[n % TAGS.length] }}>
        <svg className="rph-tag-string" viewBox="0 0 64 34" aria-hidden="true" focusable="false">
          <path d={TAG_STRING} />
        </svg>
        <svg className="rph-tag-hole" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
          <path d={TAG_HOLE} />
        </svg>
        <span className="rph-stub-k">{stubNo}</span> <span className="rph-stub-t">{stub}</span>
      </p>
    </div>
  );
}

/** A loose cut-out in each kept bay, so the floor between the plate and the figure is never a bare field. */
const KEPT_CUTS: PicKey[] = ['foundryCrane', 'memento', 'fishMarket', 'ingotMold'];

const CABLES = [0, 1, 2, 3].map((k) => wobbleLine({ seed: 7900 + k, x1: 5, y1: 0, x2: 5, y2: 84, amp: 2.2, step: 4 }));

/** Each stop's large background picture, in ride order (intro, seven dates, the section, the kept five, the end). */
const BGS: readonly PicKey[] = [
  'bgSquare', 'bgShipyard', 'bgSkating', 'bgIss', 'bgCrab', 'bgJezero', 'bgFireworks', 'bgLunar',
  'bgCircuits', 'bgLyon', 'bgMarket', 'bgRailyard', 'bgCharing', 'bgSamplebook', 'bgMoonnight',
];
/** For each date: a middle picture beside the clippings, and a foreground cut-out over the seam. */
const DATE_MID: readonly PicKey[] = ['waspTurnip', 'skatingSeason', 'skylab', 'blackBass', 'yearFair', 'circusPoster', 'cupMatch'];
const DATE_FG: readonly PicKey[] = ['anchorPlate', 'rocker', 'stagBeetle', 'greenBeetle', 'chair1902', 'dragonflyLamp', 'stamp'];
const KEPT_MID: readonly PicKey[] = ['sailor', 'playingCards', 'bean', 'brideCover'];

/** The ground of each stop of the ride, in order: the stage floods from one to the next as you ride. */
export const GROUNDS = [
  '#ff6a13', '#7d8f1c', '#e3a81a', '#008b82', '#0b0014', '#3d00ff', '#ff1fd6', '#0b0014',
  '#5b2a91', '#39ff14', '#0b0014', '#00c8d6', '#3d00ff', '#ff1fd6', '#f5ff00',
] as const;

export function HousePage() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const tall = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const [wipe, setWipe] = useState(50);
  const wipeId = useId();
  const uid = useId().replace(/[^\w-]/g, '');
  const caps = useMemo(() => picCaptions(t), [t]);
  const years = useMemo(() => yearNotes(t), [t]);
  const keptMore = useMemo(() => keptNotes(t), [t]);

  const dated = [
    [
      '1963',
      t('house.tl1963', {
        defaultValue:
          'Göteborgs Armeringsverkstad pours the slab on Verkstadsgatan and hangs a ten-tonne crane on a rail 6.2 metres up.',
      }),
      '/images/rebar-rutabaga/house-1963-800.webp',
    ],
    [
      '1971',
      t('house.tl1971', {
        defaultValue: 'The busiest year: cages for the estates going up north of the river, two shifts, sixty men.',
      }),
      undefined,
    ],
    [
      '1998',
      t('house.tl1998', {
        defaultValue:
          'The last cage leaves on a Friday. The hall stands empty for twenty-one years with the bending templates still on the wall.',
      }),
      '/images/rebar-rutabaga/house-1998-800.webp',
    ],
    [
      '2019',
      t('house.tl2019', {
        defaultValue:
          'The kitchen takes the lease and spends fourteen months taking things out: paint, a mezzanine, a dropped ceiling, a carpet somebody laid in 2004.',
      }),
      undefined,
    ],
    [
      '2021',
      t('house.tl2021', {
        defaultValue:
          'Opening night: nine courses, all of them spheres, for twenty-two people. The first rutabaga had been in salt since the lease was signed.',
      }),
      undefined,
    ],
    [
      '2023',
      t('house.tl2023', { defaultValue: 'The first star. The inspector’s only note was about the chairs.' }),
      undefined,
    ],
    ['2025', t('house.tl2025', { defaultValue: 'The second star. The chairs were not changed.' }), undefined],
  ] as const;
  const kept = [
    [
      '1963',
      t('house.keptFloor', { defaultValue: 'The slab' }),
      t('house.keptFloorBody', {
        defaultValue:
          'Board-formed, patched where the cages stood, never polished. The last course is made to look like it.',
      }),
      '/images/rebar-rutabaga/house-slab-800.webp',
    ],
    [
      '10 t',
      t('house.keptRail', { defaultValue: 'The crane rail' }),
      t('house.keptRailBody', {
        defaultValue: 'Load-tested in 2020 and certified for ten tonnes. It carries the light cables and nothing else.',
      }),
      undefined,
    ],
    [
      '20 t',
      t('house.keptBridge', { defaultValue: 'The weighbridge' }),
      t('house.keptBridgeBody', {
        defaultValue: 'Still calibrated, still in the entrance. Every guest crosses it. We covered the display.',
      }),
      undefined,
    ],
    [
      '212',
      t('house.keptTemplates', { defaultValue: 'The templates' }),
      t('house.keptTemplatesBody', {
        defaultValue:
          'Two hundred and twelve plywood bending patterns, one for every shape of bar the foundry made, hung in the private room.',
      }),
      undefined,
    ],
  ] as const;

  // The ride's geometry: where the stage sits on the page, and how far a bay is along the rail.
  const pinned = useCallback(() => typeof window !== 'undefined' && window.matchMedia(PIN).matches && !motionStill(), []);
  const range = useCallback(() => {
    const el = tall.current;
    const st = stage.current;
    if (!el || !st) return null;
    const top = el.getBoundingClientRect().top + window.scrollY;
    const navH = parseFloat(getComputedStyle(st).insetBlockStart) || 0;
    const start = top - navH;
    return { start, length: Math.max(1, el.offsetHeight - st.offsetHeight) };
  }, []);
  /** Progress along the ride (0 to 1) for a bay: the distance of the bay along the track over the distance the track can move. */
  const bayProgress = useCallback((bay: HTMLElement) => {
    const tr = track.current;
    const bays = tr?.firstElementChild as HTMLElement | null;
    if (!tr || !bays) return 0;
    const rtl = getComputedStyle(tr).direction === 'rtl';
    const b = bay.getBoundingClientRect();
    const l = bays.getBoundingClientRect();
    const from = rtl ? l.right - b.right : b.left - l.left;
    const max = bays.scrollWidth - tr.clientWidth;
    return Math.max(0, Math.min(1, max > 0 ? from / max : 0));
  }, []);

  const bayList = useCallback(() => Array.from(track.current?.querySelectorAll<HTMLElement>('.rp-bay') ?? []), []);
  const scrollToBay = useCallback(
    (bay: HTMLElement, smooth = true) => {
      const r = range();
      if (!r) return;
      // The ride holds still on each bay between its two keyframes, so aim for the middle of the hold.
      const i = bayList().indexOf(bay);
      const mid = i < 0 ? bayProgress(bay) : i / (BAYS - 1);
      window.scrollTo({ top: r.start + mid * r.length, behavior: smooth && !prefersReducedMotion() ? 'smooth' : 'auto' });
    },
    [range, bayList, bayProgress],
  );
  const step = useCallback(
    (dir: 1 | -1) => {
      const r = range();
      if (!r) return;
      const p = (window.scrollY - r.start) / r.length;
      const at = Math.round(p * (BAYS - 1));
      const next = Math.max(0, Math.min(BAYS - 1, at + dir));
      const bay = bayList()[next];
      if (bay) scrollToBay(bay);
    },
    [range, bayList, scrollToBay],
  );

  // The ride without scroll timelines: a passive scroll listener sets the paused keyframes' delay (the track, the
  // flood, the pile, the progress line). Skipped when the rail lies down into a list.
  useEffect(() => {
    const st = stage.current;
    const tr = track.current;
    if (!st || !tr) return;
    const timelines = typeof CSS !== 'undefined' && CSS.supports('animation-timeline: view()');
    if (timelines) return;
    const mq = window.matchMedia(PIN);
    const driven = [tr.firstElementChild, st, st.querySelector('.rp-prog > span'), ...st.querySelectorAll('.rph-pile > span')].filter(
      (e): e is HTMLElement => e instanceof HTMLElement,
    );
    const drive = () => {
      if (!mq.matches || motionStill()) return;
      const r = range();
      if (!r) return;
      const p = Math.max(0, Math.min(1, (window.scrollY - r.start) / r.length));
      for (const el of driven) el.style.animationDelay = `${-p}s`;
    };
    st.dataset.ride = 'js';
    drive();
    window.addEventListener('scroll', drive, { passive: true });
    return () => {
      window.removeEventListener('scroll', drive);
      delete st.dataset.ride;
      for (const el of driven) el.style.animationDelay = '';
    };
  }, [range]);

  // The swing, the flutter and the lean: one loop, idle when the stage is unseen, stopped under Still.
  const swing = useRef({ a: 0, w: 0, v: 0, lastY: -1, loads: [] as HTMLElement[], plates: [] as HTMLElement[], years: [] as HTMLElement[], lean: 0, last: '' });
  const tier = useLiveLoop(
    stage,
    (s, dt) => {
      const m = swing.current;
      const st = stage.current;
      if (!st) return;
      if (!m.loads.length) {
        m.loads = Array.from(st.querySelectorAll<HTMLElement>('.rp-load'));
        m.plates = m.loads.map((el) => el.querySelector<HTMLElement>('.rp-plate') ?? el);
        m.years = Array.from(st.querySelectorAll<HTMLElement>('.rph-year'));
      }
      const y = window.scrollY;
      if (m.lastY < 0) m.lastY = y;
      const v = dt > 0 ? (y - m.lastY) / dt : 0;
      m.lastY = y;
      m.v += (v - m.v) * Math.min(1, dt * 10);
      const target = Math.abs(m.v) > 6 ? targetAngle(m.v * 0.9) : 0;
      const steps = Math.max(1, Math.ceil(dt / (1 / 120)));
      for (let k = 0; k < steps; k++) {
        const n = swingStep(m.a, m.w, target, dt / steps);
        m.a = n.a;
        m.w = n.w;
      }
      // The properties do not inherit, so a write restyles one element; at rest the angle settles and writes stop.
      const full = tier === 'full';
      const swingNow = `${m.a.toFixed(2)}deg`;
      const moving = swingNow !== m.last || Math.abs(m.v) > 6;
      if (moving) {
        m.last = swingNow;
        m.loads.forEach((el, i) => {
          el.style.setProperty('--swing', swingNow);
          if (full) m.plates[i]!.style.setProperty('--flut', `${flutterAngle(s, i, m.v).toFixed(2)}deg`);
        });
      }
      const lean = Math.max(-9, Math.min(9, -m.v * 0.006));
      if (Math.abs(lean - m.lean) > 0.05) {
        m.lean = lean;
        for (const el of m.years) el.style.setProperty('--lean', `${lean.toFixed(2)}deg`);
      }
      // still swinging or leaning: stay on every frame until it settles, then sleep until the next scroll
      return moving || Math.abs(m.v) > 0.5 || Math.abs(m.lean) > 0.05;
    },
    {
      onStill: () => {
        const m = swing.current;
        m.a = 0;
        m.w = 0;
        m.v = 0;
        m.lastY = -1;
        m.last = '';
        for (const el of m.loads) el.style.removeProperty('--swing');
        for (const el of m.plates) el.style.removeProperty('--flut');
        for (const el of m.years) el.style.removeProperty('--lean');
      },
      scroll: true,
    },
  );
  // the first colour field of each bay morphs in a worker on the full tier (see Blob)
  const boil = useBoilWorker(tier);

  const onKey = (e: React.KeyboardEvent) => {
    if (e.target !== track.current || !pinned()) return;
    const rtl = getComputedStyle(track.current!).direction === 'rtl';
    if (e.key === 'ArrowRight') step(rtl ? -1 : 1);
    else if (e.key === 'ArrowLeft') step(rtl ? 1 : -1);
    else return;
    e.preventDefault();
  };
  // Tabbing to a control in a bay the ride has not reached brings that bay along.
  const onFocus = (e: React.FocusEvent) => {
    if (!pinned()) return;
    const bay = (e.target as HTMLElement).closest<HTMLElement>('.rp-bay');
    if (!bay) return;
    const r = range();
    const i = bayList().indexOf(bay);
    if (!r || i < 0) return;
    const p = (window.scrollY - r.start) / r.length;
    if (Math.abs(p - i / (BAYS - 1)) > 0.5 / (BAYS - 1)) scrollToBay(bay, false);
  };

  const nf = new Intl.NumberFormat(i18n.language || 'en');
  const thenAlt = t('house.thenAlt', {
    defaultValue: 'The inside of a foundry hall in the working years, an overhead crane above the floor. Not our hall.',
  });
  const nowAlt = t('house.nowAlt', {
    defaultValue: 'A long table laid for dinner under hanging lamps in a high hall. Not our hall.',
  });
  const stubNo = (n: number) => t('house.max.stubNo', { defaultValue: 'Admit one · No. {{n}}', n: String(n).padStart(3, '0') });
  const gbgLabel = (year: string) => t('house.max.gbgLabel', { defaultValue: 'Göteborg, {{year}}', year });
  const worldLabel = (year: string) => t('house.max.worldLabel', { defaultValue: 'Meanwhile, {{year}}', year });

  return (
    <BoilContext.Provider value={boil}>
    <div className="rp-page rph rp-p-house" data-tier={tier} style={SHAPES}>
      <div className="rp-tall" ref={tall}>
        <div className="rp-stage" ref={stage}>
          <p className="rph-ticker" aria-hidden="true">
            <span>
              {t('house.max.ticker', {
                defaultValue:
                  '1963 · Arendal yard opens · Vostok 6 · 1971 · Scandinavium · Mariner 9 · 1998 · 459,500 people · Zarya · 2019 · black hole · 2021 · Göteborg 400 · Ingenuity · 2023 · the party at last · Chandrayaan-3 · 2025 · Gothia Cup 50 · Blue Ghost ·',
              })}
            </span>
          </p>
          <div className="rph-pile" aria-hidden="true">
            {PILE.map((k, i) => (
              <span key={k} className={`rph-pile-${i}${PICS[k].cut ? ' rph-free' : ''}`} style={{ '--la': `var(--l${(i * 3 + 1) % LUMPS})`, '--r': `${((i * 41) % 50) - 25}deg` } as CSSProperties}>
                <img src={`${PIC}/${PICS[k].id}-${PICS[k].w}.webp`} width={PICS[k].w} height={PICS[k].h} alt="" loading="lazy" decoding="async" suppressHydrationWarning />
              </span>
            ))}
          </div>
          <div
            className="rp-track"
            ref={track}
            tabIndex={0}
            role="region"
            aria-label={t('house.trackLabelRail', {
              defaultValue: 'The house, sixty-three years from left to right. Scroll down to ride the rail, or use the arrow keys.',
            })}
            onKeyDown={onKey}
            onFocus={onFocus}
          >
            <div className="rp-bays" role="list">
              <Bay className="rp-bay-intro" trolley={false} decade="d60" seed={1} ground={GROUNDS[0]} bg={BGS[0]!} fg={['doorKey']}>
                <Cut k="saturn" slot="a" n={1} eager />
                <Cut k="poseidon" slot="b" n={2} eager />
                <Cut k="wpa" slot="c" n={3} eager />
                <header className="rp-intro">
                  <p className="rp-kicker rph-kick" style={torn(1)}>
                    {t('house.kicker', { defaultValue: 'The house' })}
                  </p>
                  <h1 className="rp-h1 rph-h1">
                    <Ransom text={t('house.title', { defaultValue: 'A foundry that kept its floor.' })} />
                  </h1>
                  <p className={`rp-lede rph-lede ${paper(3)}`} style={torn(3)}>
                    <span className="rph-flow" aria-hidden="true">
                      <img src={`${PIC}/saturn5-150.webp`} width={150} height={225} alt="" decoding="async" suppressHydrationWarning />
                    </span>
                    {t('house.lede', {
                      defaultValue:
                        'For thirty-five years the hall on Verkstadsgatan cut and bent reinforcing bar. It closed in 1998, stood empty for twenty-one years, and reopened in 2021 as a dining room for twenty-two, with the crane rail still overhead.',
                    })}
                  </p>
                  <p className="rp-hint" style={torn(4)}>
                    {t('house.hintRide', { defaultValue: 'The rail runs 1963 to 2025. Scroll down to ride it.' })}
                    <svg className="rp-hint-arrow" viewBox="0 0 48 24" aria-hidden="true" focusable="false">
                      <path d={ARROW} />
                    </svg>
                  </p>
                  <Mid k="gotaCanal" n={1} slot="e" burst />
                  <div className="rph-note">
                    <p className={`rph-scrap ${paper(4)}`} style={torn(5)}>
                      {t('house.max.scrapIntro', {
                        defaultValue: 'Beside every date, what else happened that year in Göteborg and in the world. Every load has a ticket stub.',
                      })}
                    </p>
                    <svg className="rph-note-arrow" viewBox="0 0 160 76" aria-hidden="true" focusable="false">
                      <path d={NOTE_ARROW} />
                    </svg>
                  </div>
                </header>
              </Bay>

              {dated.map(([year, text, img], i) => {
                const y = years[i]!;
                const [main, ...more] = y.pics;
                return (
                  <Bay key={year} className={i === 0 ? 'rp-bay-date rp-bay-first' : 'rp-bay-date'} decade={y.decade} seed={10 + i * 3} ground={GROUNDS[i + 1]!} bg={BGS[i + 1]!} fg={[DATE_FG[i]!]}>
                    {more.map((k, j) => (
                      <Cut key={k} k={k} slot={j === 0 ? 'b' : 'c'} n={i * 3 + j + 4} eager={i === 0} />
                    ))}
                    <Mid k={DATE_MID[i]!} n={i + 3} burst={i % 2 === 1} />
                    <Pinned k={main!} n={i} caption={caps[main!]} eager={i === 0} />
                    <svg className="rph-splat" viewBox="0 0 200 120" aria-hidden="true" focusable="false">
                      <path d={SPLATS[i % 3]} />
                    </svg>
                    <h2 className="rp-year">
                      <span className="rph-yearfield" style={torn(i + 6)}>
                        <Year year={year} />
                        <DecadeRibbon id={`${uid}-d${i}`} n={i} name={y.decadeName} />
                      </span>
                    </h2>
                    <span className="rph-bignum" aria-hidden="true">
                      <svg className="rph-burst" viewBox="0 0 120 120" focusable="false">
                        <path d={BURSTS[i % 3]} />
                      </svg>
                      <span className="rph-bignum-n">{i + 1}</span>
                    </span>
                    <Load img={img} n={i} first={i === 0} stub={y.stub} stubNo={stubNo(i + 1)} tag={t('house.loadNo', { defaultValue: 'Load {{n}} of {{total}}', n: i + 1, total: dated.length })}>
                      <p className="rp-plate-body">{text}</p>
                    </Load>
                    <div className={`rph-clip rph-gbg rph-card ${paper(i + 2)}`} style={torn(i + 1)}>
                      <svg className="rph-card-rule" viewBox="0 0 400 8" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d={CARD_RULE} />
                      </svg>
                      <p className="rph-clip-k">{gbgLabel(year)}</p>
                      <p>{y.gbg}</p>
                    </div>
                    <svg className="rph-bolt" viewBox="0 0 200 40" aria-hidden="true" focusable="false">
                      <path d={BOLTS[i % 2]} />
                    </svg>
                    <div className="rph-clip rph-world rph-balloon">
                      <svg className="rph-balloon-shape" viewBox="0 0 400 200" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d={BALLOONS[i % 3]} />
                      </svg>
                      <span className="rph-sticker" aria-hidden="true">
                        <Img pic={PICS[STICKERS[i % STICKERS.length]!]} sizes="64px" />
                      </span>
                      <p className="rph-clip-k">{worldLabel(year)}</p>
                      <p>{y.world}</p>
                    </div>
                  </Bay>
                );
              })}

              <Bay className="rp-bay-aa" decade="d90" seed={40} ground={GROUNDS[8]} bg={BGS[8]!} fg={['wallClock']}>
                <Cut k="bessemer" slot="b" n={30} />
                <Cut k="newsstand" slot="c" n={31} />
                <Mid k="spacewalk" n={9} slot="f" />
                <div className="rp-aa">
                  <div className="rp-aa-text">
                    <p className="rp-kicker rph-stamp rph-stamp-k">
                      <svg className="rph-stamp-ring" viewBox="-4 -4 208 68" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d={STAMP_RINGS[2]} />
                      </svg>
                      {t('house.engraveKicker', { defaultValue: 'Section A–A, foundry hall' })}
                    </p>
                    <h2 className="rp-h2 rph-aa-h">
                      <Ransom text={t('house.engraveTitle', { defaultValue: 'Same roof. Different trade.' })} />
                    </h2>
                    <p className={`rp-aa-p rph-frag rph-frag-a ${paper(0)}`} style={torn(7)}>
                      {t('house.then', {
                        defaultValue:
                          '1963–1998: rebar cut, bent and tied into cages on the slab, lifted by the overhead crane onto lorries at the weighbridge. Up to forty tonnes of steel a day.',
                      })}
                    </p>
                    <svg className="rph-scribble" viewBox="0 0 160 60" aria-hidden="true" focusable="false">
                      <path d={SCRIBBLES[0]} />
                    </svg>
                    <p className={`rp-aa-p rph-frag rph-frag-b ${paper(1)}`} style={torn(8)}>
                      {t('house.now', {
                        defaultValue:
                          'Since 2021: six blackened-steel tables of twelve-millimetre plate, twenty-two chairs of steam-bent ash, twenty-four bulbs and the crane rail, which carries nothing.',
                      })}
                    </p>
                  </div>
                  <div className="rp-aa-figs">
                    <figure className="rp-aa-live">
                      <HallWipe
                        wipe={wipe}
                        then="/images/rebar-rutabaga/house-hall-then-1200.webp"
                        now="/images/rebar-rutabaga/house-hall-now-1200.webp"
                        thenAlt={thenAlt}
                        nowAlt={nowAlt}
                      />
                      <label className="rp-wipe" htmlFor={wipeId}>
                        <span className="rph-wipe-end">
                          <bdi>1963–98</bdi>
                        </span>
                        <span className="rph-range">
                          <svg className="rph-range-track" viewBox="0 0 400 20" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                            <path d={RANGE_TRACK} />
                          </svg>
                          <input
                            id={wipeId}
                            type="range"
                            min={0}
                            max={100}
                            step={1}
                            value={wipe}
                            onChange={(e) => setWipe(Number(e.target.value))}
                            aria-label={t('house.wipeLabel', { defaultValue: 'Slide between the foundry years and the dining room' })}
                            aria-valuetext={t('house.wipeValue', { defaultValue: '{{pct}} per cent foundry', pct: 100 - wipe })}
                          />
                        </span>
                        <span className="rph-wipe-end">
                          <bdi>2021</bdi>
                        </span>
                      </label>
                    </figure>
                    <div className="rp-aa-still">
                      <figure>
                        <img src="/images/rebar-rutabaga/house-hall-then-1200.webp" width={1600} height={1000} alt={thenAlt} loading="lazy" decoding="async" suppressHydrationWarning />
                        <figcaption className="rp-tag" style={torn(8)}>
                          <bdi>1963–98</bdi>
                        </figcaption>
                      </figure>
                      <figure>
                        <img src="/images/rebar-rutabaga/house-hall-now-1200.webp" width={1600} height={1000} alt={nowAlt} loading="lazy" decoding="async" suppressHydrationWarning />
                        <figcaption className="rp-tag" style={torn(9)}>
                          <bdi>2021</bdi>
                        </figcaption>
                      </figure>
                    </div>
                    <p className="rp-photo-note" style={torn(2)}>
                      {t('house.photoNote', { defaultValue: 'Two halls that are not ours: a foundry floor, and a table laid in a hall like it.' })}
                    </p>
                  </div>
                </div>
              </Bay>

              <Bay className="rp-bay-keptintro" trolley={false} decade="dnow" seed={43} ground={GROUNDS[9]} bg={BGS[9]!} fg={['scarab']}>
                <Cut k="circus" slot="a" n={33} />
                <Cut k="ingotMold" slot="c" n={34} />
                <Mid k="ace" n={11} slot="d" burst />
                <Mid k="tradeCard2" n={12} slot="f" />
                <div className={`rp-kept-head ${paper(2)}`} style={torn(4)}>
                  <p className="rp-kicker rph-stamp rph-stamp-k">
                    <svg className="rph-stamp-ring" viewBox="-4 -4 208 68" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                      <path d={STAMP_RINGS[1]} />
                    </svg>
                    {t('house.keptKicker', { defaultValue: 'Kept, not restored' })}
                  </p>
                  <h2 className="rp-h2">
                    <Ransom text={t('house.keptTitle', { defaultValue: 'Nothing distressed, nothing pretending.' })} />
                  </h2>
                </div>
              </Bay>
              {kept.map(([fig, title, body, img], i) => {
                const more = keptMore[i]!;
                const fill = PICS[BGS[10 + i]!];
                return (
                  <Bay key={title} className="rp-bay-kept" decade="dnow" seed={46 + i * 3} ground={GROUNDS[10 + i]!} bg={BGS[10 + i]!} fg={[KEPT_CUTS[(i + 1) % 4]!]}>
                    <Cut k={KEPT_CUTS[i]!} slot="c" n={50 + i} />
                    <Mid k={KEPT_MID[i]!} n={i + 14} burst={i % 2 === 0} />
                    <Pinned k={more.pics[0]!} n={i + 7} caption={caps[more.pics[0]!]} />
                    <p className="rp-year rp-year-kept" aria-hidden="true">
                      <span className="rph-yearfield" style={torn(i + 3)}>
                        <bdi className="rph-fill" style={{ '--fill': `url(${PIC}/${fill.id}-${fill.w}.webp)` } as CSSProperties}>
                          {fig}
                        </bdi>
                      </span>
                    </p>
                    <Load img={img} n={i + 7} stub={more.stub} stubNo={stubNo(i + 8)}>
                      <h3 className="rp-plate-title">{title}</h3>
                      <p className="rp-plate-body">{body}</p>
                    </Load>
                  </Bay>
                );
              })}

              <Bay className="rp-bay-end" trolley={false} decade="dnow" seed={60} ground={GROUNDS[14]} bg={BGS[14]!} fg={['greenBeetle']}>
                <Cut k="moon" slot="a" n={40} />
                <Cut k="parrot" slot="b" n={41} />
                <Cut k="zarya" slot="c" n={42} />
                <Mid k="saturn5" n={15} slot="d" burst />
                <div className="rp-end">
                  <p className="rp-closing">
                    <span style={torn(6)}>{t('house.closingLine', { defaultValue: 'Cross the weighbridge. Nobody will read the number.' })}</span>
                  </p>
                  <div className="rp-end-links">
                    <RrLink to="/rebar-rutabaga/reservations" className="rph-btn">
                      <span className="rph-btn-field" aria-hidden="true" />
                      <span className="rph-btn-label">{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
                    </RrLink>
                    <RrLink to="/rebar-rutabaga/rooms" className="rph-link">
                      <span className="rph-btn-field" aria-hidden="true" />
                      <span className="rph-btn-label">{t('house.toRooms', { defaultValue: 'The rooms' })}</span>
                    </RrLink>
                  </div>
                  <p className={`rp-end-figs rph-card ${paper(5)}`} style={torn(7)}>
                    {t('house.figs', {
                      defaultValue: '{{tonnes}} tonnes a day, 1963 to 1998. Rail at 6.2 metres. {{templates}} templates on the wall.',
                      tonnes: nf.format(40),
                      templates: nf.format(212),
                    })}
                  </p>
                </div>
              </Bay>
            </div>
          </div>

          <div className="rp-controls">
            <button type="button" className="rp-ctl" onClick={() => step(-1)} aria-label={t('house.prev', { defaultValue: 'Back along the rail' })}>
              <span className="rph-btn-field" aria-hidden="true" />
              <svg className="rp-ctl-arrow rp-ctl-back" viewBox="0 0 48 24" aria-hidden="true" focusable="false">
                <path d={ARROW} />
              </svg>
            </button>
            <button type="button" className="rp-ctl" onClick={() => step(1)} aria-label={t('house.next', { defaultValue: 'Forward along the rail' })}>
              <span className="rph-btn-field" aria-hidden="true" />
              <svg className="rp-ctl-arrow" viewBox="0 0 48 24" aria-hidden="true" focusable="false">
                <path d={ARROW} />
              </svg>
            </button>
          </div>
          <div className="rp-prog" aria-hidden="true">
            <span>
              <svg viewBox="0 0 1000 10" preserveAspectRatio="none" focusable="false">
                <path d={PROG_LINE} />
              </svg>
            </span>
          </div>
        </div>
      </div>
    </div>
    </BoilContext.Provider>
  );
}

const RANGE_TRACK = wobbleLine({ seed: 7950, x1: 4, y1: 10, x2: 396, y2: 10, amp: 5, step: 8 });
const PROG_LINE = wobbleLine({ seed: 7960, x1: 0, y1: 5, x2: 1000, y2: 5, amp: 3.5, step: 12 });
