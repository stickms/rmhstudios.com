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
 * Motion. At rest, CSS: dockets flap in a draught, produce tumbles along the rails, pictures bob and sway, the ticker
 * crawls, the signal lamp blinks. On scroll, CSS scroll-driven animations: the title's words come apart, pictures ride
 * four parallax depths, colour slabs sweep, the ruler's fuse burns through the seating, the map slip swings in,
 * supplier rows slide from alternating sides; and the stepped print of each rail (armed by script, louder now). One
 * `useLiveLoop` per rail bends its bar by the scroll speed, and one per section boils the colour slabs behind it (full
 * tier only). The server renders the still composition and the pass board for the render time; the client keeps the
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
import { blobPath, jitterPolygonCss, polygonCss, wobbleLine, type Pt } from '@/lib/rebar-rutabaga/organic';
import { courseText, techniqueText } from './copy';
import { kitchenCaptions, stationTools, supplierStory, type KitchenPic, type ToolId } from './kitchen-copy';
import { RrLink } from './shared';
import { prefersReducedMotion } from './motion/prefers';
import { useLiveLoop } from './motion/useLiveLoop';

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
        />
      </span>
      <figcaption className="rk-cap">
        <Field seed={seed + 900} tear={2.6} />
        <span>{caption}</span>
      </figcaption>
    </figure>
  );
}

// ── the boiling colour slabs behind each section ─────────────────────────

interface SlabSpec {
  seed: number;
  cx: number;
  cy: number;
  r: number;
  aspect: number;
  fill: 'tomato' | 'teal' | 'lemon' | 'ultra' | 'plum' | 'shrimp';
}

/** Decorative blobs of clashing colour, stretched over a section. Full tier: their outlines boil. */
function Slabs({ slabs, className }: { slabs: readonly SlabSpec[]; className?: string }) {
  const ref = useRef<SVGSVGElement>(null);
  const shape = (s: SlabSpec, t: number) => blobPath({ seed: s.seed, cx: s.cx, cy: s.cy, r: s.r, aspect: s.aspect, roughness: 0.26, spikes: 0.03, points: 110, t });
  const acc = useRef(0);
  const full = useRef(false);
  const tier = useLiveLoop(
    ref,
    (sec, dt) => {
      if (!full.current) return; // lite keeps the still slabs: no path morphing
      acc.current += dt;
      if (acc.current < 1 / 24) return; // the boil is slow: 24 shape updates a second is plenty
      acc.current = 0;
      const paths = ref.current?.querySelectorAll('path');
      if (!paths) return;
      slabs.forEach((s, i) => paths[i]?.setAttribute('d', shape(s, sec * 0.05 + i)));
    },
    {
      onStill: () => {
        const paths = ref.current?.querySelectorAll('path');
        slabs.forEach((s, i) => paths?.[i]?.setAttribute('d', shape(s, 0)));
      },
    },
  );
  full.current = tier === 'full';
  return (
    <svg ref={ref} className={`rk-slabs ${className ?? ''}`} viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      {slabs.map((s) => (
        <path key={s.seed} className={`rk-slab rk-f-${s.fill}`} d={shape(s, 0)} />
      ))}
    </svg>
  );
}

// ── the rail bar: bends with the scroll ──────────────────────────────────

/** Scroll speed, px a second, smoothed; read by every rail's loop. Written by one passive listener in the page. */
const scrollFeel = { v: 0, y: 0, at: 0 };

function railD(seed: number, t: number, bend: number) {
  return wobbleLine({ seed, x1: 0, y1: 20, x2: 1000, y2: 20, amp: 5 + bend, step: 20, t });
}

function RailBar({ seed }: { seed: number }) {
  const ref = useRef<SVGSVGElement>(null);
  const full = useRef(false);
  const tier = useLiveLoop(
    ref,
    (sec) => {
      if (!full.current) return;
      const bend = Math.min(14, Math.abs(scrollFeel.v) / 160);
      ref.current?.firstElementChild?.setAttribute('d', railD(seed, sec * 0.08, bend));
    },
    { onStill: () => ref.current?.firstElementChild?.setAttribute('d', railD(seed, 0, 0)) },
  );
  full.current = tier === 'full';
  return (
    <svg ref={ref} className="rk-bar" viewBox="0 0 1000 40" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path d={railD(seed, 0, 0)} />
    </svg>
  );
}

/** A piece of produce tumbling along a rail. Decorative; a cut-out on its own alpha. */
function Tumble({ name, i }: { name: KitchenPic; i: number }) {
  const p = PICS[name];
  return (
    <span className={`rk-tumble rk-tumble-${i}`} aria-hidden="true">
      <img src={`${DIR}/${name}-${p.w[0]}.webp`} width={p.w[0]} height={Math.round((p.h * p.w[0]) / p.w[1])} alt="" loading="lazy" decoding="async" />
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
      return t('kitchen.max.passNow', { defaultValue: 'On the pass now. Leaves at {{time}}.', time: clockText(d.leaves) });
    case 'gone':
      return t('kitchen.max.passGone', { defaultValue: 'Left the pass at {{time}}, {{n}} min ago.', time: clockText(d.left), n: d.ago });
    case 'due':
      return t('kitchen.max.passDue', { defaultValue: 'Leaves the pass in {{n}} min, at {{time}}.', time: clockText(d.leaves), n: d.inMin });
    case 'later':
      if (d.today)
        return d.seating === 0
          ? t('kitchen.max.passTonight1', { defaultValue: 'Tonight at {{time}}, first seating.', time: clockText(d.leaves) })
          : t('kitchen.max.passTonight2', { defaultValue: 'Tonight at {{time}}, second seating.', time: clockText(d.leaves) });
      return t('kitchen.max.passNext', { defaultValue: 'Next on the pass {{day}} at {{time}}.', day: dayName(d.day), time: clockText(d.leaves) });
  }
}

function boardLine(b: PassBoard, t: TFunction, dayName: (d: Ymd) => string): string {
  const time = clockText(b.now);
  const first = b.dockets[0]!;
  const at = first.kind === 'later' ? clockText(first.leaves) : '';
  if (!b.live && b.today) return t('kitchen.max.boardCold', { defaultValue: 'Stockholm time {{time}}. The pass is cold. The next docket leaves at {{at}} tonight.', time, at });
  if (!b.live) return t('kitchen.max.boardClosed', { defaultValue: 'Stockholm time {{time}}. The pass is cold until {{day}}. The first docket leaves at {{at}}.', time, at, day: dayName(b.day) });
  if (b.onPass !== null) return t('kitchen.max.boardPass', { defaultValue: 'Stockholm time {{time}}. A seating is at the table, and No. {{no}} is on the pass now.', time, no: b.onPass + 1 });
  const n = nextDocket(b);
  if (n !== null) {
    const d = b.dockets[n]!;
    return t('kitchen.max.boardDue', { defaultValue: 'Stockholm time {{time}}. A seating is at the table. No. {{no}} leaves the pass in {{n}} min.', time, no: n + 1, n: d.kind === 'due' ? d.inMin : 0 });
  }
  return t('kitchen.max.boardDone', { defaultValue: 'Stockholm time {{time}}. Every docket of this seating has left the pass; the table is on its last course.', time });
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
      <Slabs
        slabs={[
          { seed: 101, cx: 22, cy: 30, r: 26, aspect: 1.4, fill: 'tomato' },
          { seed: 102, cx: 82, cy: 22, r: 24, aspect: 1.2, fill: 'teal' },
          { seed: 103, cx: 70, cy: 84, r: 22, aspect: 1.6, fill: 'lemon' },
          { seed: 104, cx: 10, cy: 86, r: 18, aspect: 1.3, fill: 'ultra' },
        ]}
      />
      <div className="rk-collage rk-collage-head">
        <Pic name="heda" seed={11} caption={cap.heda} className="rk-p-heda rk-depth-2 rk-sway" eager sizes="(max-width: 800px) 40vw, 22vw" />
        <Pic name="lobster" seed={12} caption={cap.lobster} className="rk-p-lobster rk-depth-3 rk-bob" eager sizes="(max-width: 800px) 54vw, 26vw" />
        <Pic name="bluebell" seed={13} caption={cap.bluebell} className="rk-p-bluebell rk-depth-1 rk-roll" eager sizes="(max-width: 800px) 30vw, 13vw" />
        <Pic name="asparagus" seed={14} caption={cap.asparagus} className="rk-p-asparagus rk-depth-4 rk-bob" sizes="(max-width: 800px) 46vw, 22vw" />
        <Pic name="vendor" seed={15} caption={cap.vendor} className="rk-p-vendor rk-depth-2 rk-sway" sizes="(max-width: 800px) 26vw, 11vw" />
        <Pic name="cuneiform" seed={45} caption={cap.cuneiform} className="rk-p-cuneiform rk-depth-1 rk-bob" sizes="(max-width: 800px) 30vw, 13vw" />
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
              <span key={i} className="rk-word" style={{ '--i': i, '--rot': `${((i * 47) % 23) - 11}deg`, '--dx': `${((i * 37) % 13) - 6}` } as CSSProperties}>
                {w}
              </span>
            )).flatMap((el, i) => (i < words.length - 1 ? [el, ' '] : [el]))}
          </span>
        </h1>
        <p className="rp-lede rk-lede">
          <Field seed={23} />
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
        <p className="rk-market">
          <Field seed={26} tear={5} />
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

const DOCKET_FIELDS = ['cream', 'lemon', 'shrimp', 'teal', 'tomato', 'cream', 'lemon', 'teal', 'shrimp'] as const;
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
      <Slabs
        slabs={[
          { seed: 201, cx: 88, cy: 10, r: 20, aspect: 1.5, fill: 'ultra' },
          { seed: 202, cx: 6, cy: 40, r: 16, aspect: 1.1, fill: 'lemon' },
          { seed: 203, cx: 94, cy: 62, r: 18, aspect: 1.3, fill: 'tomato' },
          { seed: 204, cx: 30, cy: 96, r: 22, aspect: 1.8, fill: 'teal' },
        ]}
      />
      <div className="rk-collage rk-collage-service">
        <Pic name="semaphore" seed={31} caption={cap.semaphore} className="rk-p-semaphore rk-depth-3 rk-signal" sizes="(max-width: 800px) 34vw, 16vw" />
        <Pic name="modelboard" seed={32} caption={cap.modelboard} className="rk-p-modelboard rk-depth-1" sizes="(max-width: 800px) 60vw, 26vw" />
        <Pic name="munkedal" seed={33} caption={cap.munkedal} className="rk-p-munkedal rk-depth-2 rk-sway" sizes="(max-width: 800px) 80vw, 34vw" />
      </div>
      <div className="rk-service-head">
        <div className="rk-service-words">
          <Field seed={34} tear={2} />
          <p className="rk-kicker">{t('kitchen.serviceKicker', { defaultValue: 'One seating' })}</p>
          <h2 id="rp-service" className="rk-h2">
            {t('kitchen.serviceTitle', { defaultValue: 'Nine courses in two hours and fifty minutes.' })}
          </h2>
          <p className="rk-lede-s">
            {t('kitchen.serviceLede', {
              defaultValue:
                'Each sphere holds for about four minutes, so the kitchen does not plate a course until the table before it is cleared. This is when each one leaves the pass, counted from the moment you sit down.',
            })}
          </p>
        </div>
        <p className="rk-led" aria-hidden="true">
          <Field seed={35} tear={5} />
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
        <div className="rk-rail" data-rail="" key={from}>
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
                            <span className="rk-dkt-small">{t('kitchen.dktLeaves', { defaultValue: 'Leaves the pass' })}</span>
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
                        <p className="rk-dkt-spec">{techniqueText(c.technique, t).name}</p>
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
                        <p className="rk-dkt-pair">{text.pairing}</p>
                        <p className="rk-pass" data-pass={d.kind} suppressHydrationWarning>
                          {docketLine(d, t, dayName)}
                        </p>
                      </article>
                    </li>
                  );
                })}
              </ol>
            </div>
          </div>
        </div>
      ))}
    </section>
  );
}

// ── the prep sheet and the stations ──────────────────────────────────────

function PrepSheet() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <div className="rk-slot rk-slot-prep" style={{ '--i': 0, '--flap': '4.6s', '--tilt': '-1.2deg' } as CSSProperties}>
      <span className="rk-clip" aria-hidden="true">
        <svg viewBox="0 0 60 26" focusable="false">
          <path d={blobPath({ seed: 701, cx: 30, cy: 13, r: 11, aspect: 2.4, roughness: 0.24, spikes: 0.12 })} />
        </svg>
      </span>
      <article className="rk-dkt rk-dkt-prep rk-on-lemon" aria-labelledby="rp-tech">
        <Field seed={702} tear={1.6} className="rk-paper" />
        <header className="rk-dkt-head">
          <span className="rk-dkt-no">{t('kitchen.techKicker', { defaultValue: 'Hydrocolloids' })}</span>
          <span className="rk-dkt-small">{t('kitchen.prepStamp', { defaultValue: 'Prep sheet' })}</span>
        </header>
        <h2 id="rp-tech" className="rk-dkt-title">
          {t('kitchen.techTitle', { defaultValue: 'Six ways to give a liquid a skin.' })}
        </h2>
        <ol className="rk-prep">
          {TECHNIQUES.map((id, n) => {
            const tx = techniqueText(id, t);
            const used = COURSES.filter((c) => c.technique === id);
            return (
              <li key={id}>
                <h3>
                  <span aria-hidden="true">{String(n + 1).padStart(2, '0')}</span> {tx.name}
                </h3>
                <p>{tx.body}</p>
                <p className="rk-prep-used">
                  {t('kitchen.techUsed', { defaultValue: 'On tonight’s menu:' })}{' '}
                  {used.map((c, k) => (
                    <span key={c.id}>
                      {k > 0 ? ', ' : ''}
                      <RrLink to={`/rebar-rutabaga/menu/${c.id}`}>{courseText(c.id, t).name}</RrLink>
                    </span>
                  ))}
                </p>
              </li>
            );
          })}
        </ol>
      </article>
    </div>
  );
}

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
      <article className="rk-dkt rk-dkt-stations rk-on-cream" aria-labelledby="rp-brigade">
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
                  <td data-label={t('kitchen.colDuty', { defaultValue: 'What they own' })}>{duty}</td>
                  <td className="rk-tool" data-tool={tool.id} data-label={toolCol}>
                    <ToolDrawing id={tool.id} seed={800 + k * 17} />
                    <span className="rk-tool-words">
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
      <figure className="rk-dkt rk-dkt-map rk-on-cream">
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
          {t('kitchen.mapLegend', {
            defaultValue:
              'Radius is distance, drawn linear: rings at 100, 500 and 1,000 km. Each dot sits at its distance in the table (by road) on the bearing to the named place. Cod (2 km) and coffee (4 km) sit under the cross at the centre. The cloudberry family’s location is withheld: its dot is at the middle of Norrbotten.',
          })}
        </figcaption>
      </figure>
    </div>
  );
}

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
                    {tx.from}
                    <span className="rk-story" data-story={p.id}>
                      <b>{storyLabel}</b> {supplierStory(p.id, t)}
                    </span>
                  </td>
                  <td className="rk-r rk-km">{t('kitchen.km', { defaultValue: '{{km}} km', km: p.km })}</td>
                  <td className="rk-r rk-crow" data-label={crowCol}>
                    {t('kitchen.km', { defaultValue: '{{km}} km', km: crowKm(p.id) })}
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
      { threshold: 0.12 },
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

  return (
    <div className="rp-page rp-p-kitchen" ref={root}>
      <Head board={board} />

      <Service board={board} />

      <section className="rk-rails2" aria-label={t('kitchen.sheetsLabel', { defaultValue: 'Prep sheet and stations' })}>
        <Slabs
          slabs={[
            { seed: 1001, cx: 12, cy: 18, r: 22, aspect: 1.2, fill: 'plum' },
            { seed: 1002, cx: 90, cy: 40, r: 20, aspect: 1.4, fill: 'lemon' },
            { seed: 1003, cx: 50, cy: 90, r: 26, aspect: 2, fill: 'tomato' },
          ]}
        />
        <div className="rk-collage rk-collage-sheets">
          <Pic name="kalf" seed={41} caption={cap.kalf} className="rk-p-kalf rk-depth-2 rk-sway" sizes="(max-width: 800px) 50vw, 22vw" />
          <Pic name="turkeypie" seed={42} caption={cap.turkeypie} className="rk-p-turkeypie rk-depth-1" sizes="(max-width: 800px) 60vw, 26vw" />
          <Pic name="eggplant" seed={43} caption={cap.eggplant} className="rk-p-eggplant rk-depth-3 rk-spin" sizes="(max-width: 800px) 40vw, 18vw" />
          <Pic name="radish" seed={44} caption={cap.radish} className="rk-p-radish rk-depth-4 rk-sway" sizes="(max-width: 800px) 26vw, 12vw" />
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
        <Slabs
          slabs={[
            { seed: 1101, cx: 86, cy: 14, r: 22, aspect: 1.3, fill: 'teal' },
            { seed: 1102, cx: 8, cy: 52, r: 20, aspect: 1.1, fill: 'ultra' },
            { seed: 1103, cx: 70, cy: 92, r: 24, aspect: 1.7, fill: 'lemon' },
          ]}
        />
        <div className="rk-collage rk-collage-sup">
          <Pic name="yesbay" seed={51} caption={cap.yesbay} className="rk-p-yesbay rk-depth-2 rk-sway" sizes="(max-width: 800px) 70vw, 30vw" />
          <Pic name="nordkyn" seed={52} caption={cap.nordkyn} className="rk-p-nordkyn rk-depth-3 rk-bob" sizes="(max-width: 800px) 44vw, 18vw" />
          <Pic name="labeler" seed={53} caption={cap.labeler} className="rk-p-labeler rk-depth-1 rk-shake" sizes="(max-width: 800px) 34vw, 15vw" />
          <Pic name="tomato" seed={55} caption={cap.tomato} className="rk-p-tomato rk-depth-2 rk-bob" sizes="(max-width: 800px) 44vw, 20vw" />
          <Pic name="citron" seed={56} caption={cap.citron} className="rk-p-citron rk-depth-3 rk-sway" sizes="(max-width: 800px) 36vw, 16vw" />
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
        <Slabs
          slabs={[
            { seed: 1201, cx: 20, cy: 50, r: 30, aspect: 1.6, fill: 'tomato' },
            { seed: 1202, cx: 80, cy: 50, r: 28, aspect: 1.5, fill: 'ultra' },
          ]}
        />
        <div className="rk-collage rk-collage-foot">
          <Pic name="locomotive" seed={54} caption={cap.locomotive} className="rk-p-locomotive rk-chug" sizes="(max-width: 800px) 46vw, 20vw" />
        </div>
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
  );
}
