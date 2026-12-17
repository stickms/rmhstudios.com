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
import { PASS, PLATFORM, ROOMS, ROOM_ORDER, SHEET, SHOP_TABLE, TABLES, bulbs, hallChairs, metresPerPx, shopChairs, viewFor } from '@/lib/rebar-rutabaga/plan';
import type { Rect, RoomId } from '@/lib/rebar-rutabaga/plan';
import { DINING, HALL_SEATS } from '@/lib/rebar-rutabaga/dining';
import { CONSTELLATIONS, ROOM_CONSTELLATION, chartPoints, highestAltitude, sevenPmAt, type Constellation, type SevenPm } from '@/lib/rebar-rutabaga/rooms-sky';
import { barb, inkLine, inkRect, lump, splat } from '@/lib/rebar-rutabaga/rooms-ink';
import { blobPath, jitterPolygonCss, polygonCss, rng, wobbleLine } from '@/lib/rebar-rutabaga/organic';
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
];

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

/** A decorative picture: a parallax layer, a bob inside it, the picture masked by a blob unless it floats on alpha. */
function Cut({ pic, className, seed, depth = 2, sizes, eager, rough = 0.16 }: { pic: Pic; className: string; seed: number; depth?: 1 | 2 | 3 | 4; sizes: string; eager?: boolean; rough?: number }) {
  const style: CSSProperties | undefined = pic.cut ? undefined : { clipPath: polygonCss({ seed, roughness: rough, spikes: 0.04 }) };
  return (
    <span className={`ro-cut ro-d${depth} ${className}`} aria-hidden="true">
      <span className="ro-bob">
        <img
          src={srcOf(pic, pic.widths[0]!)}
          srcSet={pic.widths.map((w) => `${srcOf(pic, w)} ${w}w`).join(', ')}
          sizes={sizes}
          width={pic.w}
          height={pic.h}
          alt=""
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          style={style}
        />
      </span>
    </span>
  );
}

/** A flat colour field with a torn outline for text to sit on. The clip is on a decorative child, never on a control. */
function Field({ seed, tone, className = '', children, as: As = 'div', id, labelledBy, tear = 2.2 }: { seed: number; tone: 'lime' | 'orange' | 'pink' | 'ultra' | 'violet' | 'paper'; className?: string; children: ReactNode; as?: 'div' | 'section' | 'header' | 'li' | 'footer' | 'figure'; id?: string; labelledBy?: string; tear?: number }) {
  return (
    <As className={`ro-field ro-t-${tone} ${className}`} id={id} aria-labelledby={labelledBy}>
      <span className="ro-field-bg" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed, tear, perSide: 22 }) }} />
      {children}
    </As>
  );
}

/** A blob drawn in a 100 × 100 box (stretched): a colour mass behind the collage. */
function Blob({ seed, className, rough = 0.24 }: { seed: number; className: string; rough?: number }) {
  return (
    <svg className={`ro-blob ${className}`} viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path d={blobPath({ seed, cx: 50, cy: 50, r: 42, roughness: rough, spikes: 0.05 })} />
    </svg>
  );
}

// ── constellations ────────────────────────────────────────────────────

/** A constellation as freehand lines between spiky star splats, in a w × h box at (x, y). */
function Figure({ c, x, y, w, h, seed, amp = 1.2, starScale = 1, className }: { c: Constellation; x: number; y: number; w: number; h: number; seed: number; amp?: number; starScale?: number; className?: string }) {
  const pts = chartPoints(c, w, h, Math.min(w, h) * 0.12);
  return (
    <g className={className} transform={`translate(${x} ${y})`}>
      {c.lines.map(([a, b], i) => (
        <path key={`l${i}`} className="ro-fig-line" d={wobbleLine({ seed: seed + i * 5, x1: pts[a]!.x, y1: pts[a]!.y, x2: pts[b]!.x, y2: pts[b]!.y, amp, step: Math.max(2, w / 40) })} />
      ))}
      {pts.map((p, i) => (
        <path key={`s${i}`} className="ro-star" style={{ '--tw': `${2.2 + ((i * 7 + seed) % 9) * 0.37}s` } as CSSProperties} d={splat(p.x, p.y, (1.6 + (5 - p.mag) * 1.5) * starScale, seed + i * 11, 5 + (i % 3))} />
      ))}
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

function InkRect({ k, r, seed, amp = 0.09, room, reg, className }: { k: string; r: Rect; seed: number; amp?: number; room: RoomId; reg: Reg; className: string }) {
  return <path ref={reg(k, r, seed, amp, room)} className={className} d={inkRect(r, seed, { amp })} />;
}

function Dim({ x1, y1, x2, y2, label, side, seed }: { x1: number; y1: number; x2: number; y2: number; label: string; side: 'h' | 'v'; seed: number }) {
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

function Sheet({ sel, view, svgRef, reg, t }: { sel: RoomId | null; view: Rect; svgRef: React.RefObject<SVGSVGElement | null>; reg: Reg; t: TFunction }) {
  const chairs = useMemo(() => hallChairs(), []);
  const shop = useMemo(() => shopChairs(), []);
  const lamps = useMemo(() => bulbs(), []);
  const grid = useMemo(() => {
    const out: string[] = [];
    for (let x = Math.ceil(SHEET.x / 5) * 5; x <= SHEET.x + SHEET.w; x += 5) out.push(inkLine(x, SHEET.y + 0.2, x, SHEET.y + SHEET.h - 0.2, 400 + x, { amp: 0.1, step: 0.8 }));
    for (let y = Math.ceil(SHEET.y / 5) * 5; y <= SHEET.y + SHEET.h; y += 5) out.push(inkLine(SHEET.x + 0.2, y, SHEET.x + SHEET.w - 0.2, y, 600 + y, { amp: 0.1, step: 0.8 }));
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
      aria-label={t('rooms.sheetLabel', {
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
      {bloomR ? <path key={sel} className="ro-bloom" d={inkRect({ x: bloomR.x - 0.35, y: bloomR.y - 0.35, w: bloomR.w + 0.7, h: bloomR.h + 0.7 }, 900 + ROOM_ORDER.indexOf(sel!), { amp: 0.22, over: 0.5 })} /> : null}

      {/* the weighbridge lobby */}
      <g className="ro-room-g" data-on={on('weighbridge')}>
        <InkRect k="sw" r={sw} seed={11} room="weighbridge" reg={reg} className="ro-wall" />
        <InkRect k="platform" r={PLATFORM} seed={21} amp={0.06} room="weighbridge" reg={reg} className="ro-furn" />
        <path className="ro-hair" d={inkLine(PLATFORM.x, PLATFORM.y, PLATFORM.x + PLATFORM.w, PLATFORM.y + PLATFORM.h, 31) + inkLine(PLATFORM.x + PLATFORM.w, PLATFORM.y, PLATFORM.x, PLATFORM.y + PLATFORM.h, 32)} />
        <text className="ro-label" x={sw.x} y={sw.y + sw.h + 0.9}>
          {t('rooms.bridgeTitle', { defaultValue: 'The weighbridge' })}
        </text>
        <text className="ro-note" x={sw.x + 0.5} y={sw.y + 1}>
          {t('rooms.sheetPlatform', { defaultValue: 'Platform scale, 20 t' })}
        </text>
      </g>

      {/* the foundry hall */}
      <g className="ro-room-g" data-on={on('hall')}>
        <InkRect k="hall" r={hall} seed={41} amp={0.12} room="hall" reg={reg} className="ro-wall" />
        <path className="ro-door" d={inkLine(hall.x, 6, hall.x, 8, 43, { amp: 0.05, step: 0.2 }) + inkLine(hall.x + hall.w, 6, hall.x + hall.w, 8, 44, { amp: 0.05, step: 0.2 })} />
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
          {t('rooms.hallTitle', { defaultValue: 'The foundry hall' })}
        </text>
      </g>

      {/* the bath and the pass, along the north wall */}
      <g className="ro-room-g" data-on={sel === 'bath' || sel === 'hall' ? 'true' : 'false'}>
        <InkRect k="bath" r={bath} seed={171} amp={0.07} room="bath" reg={reg} className="ro-bathbox" />
        <path className="ro-hair ro-water" d={inkLine(bath.x + 0.3, bath.y + 0.9, bath.x + bath.w - 0.3, bath.y + 0.9, 173, { amp: 0.16, step: 0.2 })} />
        <InkRect k="pass" r={PASS} seed={181} amp={0.05} room="bath" reg={reg} className="ro-furn" />
        <text className="ro-note" x={bath.x} y={bath.y - 0.5}>
          {t('rooms.sheetBath', { defaultValue: 'Calcium bath, 4 °C, behind glass' })}
        </text>
        <text className="ro-note" x={PASS.x} y={PASS.y + PASS.h + 0.7}>
          {t('rooms.sheetPass', { defaultValue: 'Pass, 4.8 m' })}
        </text>
      </g>

      {/* the pattern shop */}
      <g className="ro-room-g" data-on={on('patterns')}>
        <InkRect k="sp" r={sp} seed={201} room="patterns" reg={reg} className="ro-wall" />
        <path className="ro-templates" aria-hidden="true" d={inkRect({ x: sp.x + 0.35, y: sp.y + 0.35, w: sp.w - 0.7, h: sp.h - 0.7 }, 205, { amp: 0.06, over: 0 })} />
        <InkRect k="shoptable" r={shopTable} seed={211} amp={0.05} room="patterns" reg={reg} className="ro-furn" />
        {shop.map((c, i) => (
          <path key={i} className="ro-chair" d={lump(c.x + 0.5, c.y, 0.27, 220 + i)} />
        ))}
        {[0, 1, 2].map((i) => (
          <path key={i} className="ro-flame" d={splat(SHOP_TABLE.x + 0.5 + 0.9 + i * 1.8, SHOP_TABLE.y + 0.5, 0.32, 240 + i)} />
        ))}
        <text className="ro-label" x={sp.x + 0.6} y={sp.y + sp.h + 0.9}>
          {t('rooms.patternsTitle', { defaultValue: 'The pattern shop' })}
        </text>
        <text className="ro-note" x={sp.x + 0.4} y={sp.y - 0.6}>
          {t('rooms.sheetTemplates', { defaultValue: '212 templates on the walls' })}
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
          <Dim seed={310} x1={ROOMS[sel].x - 1.4} y1={ROOMS[sel].y} x2={ROOMS[sel].x - 1.4} y2={ROOMS[sel].y + ROOMS[sel].h} label={`${fmt(ROOMS[sel].h)} m`} side="v" />
        </g>
      ) : null}
    </svg>
  );
}

/** The constellations that drift over the plan, under its ink (each over its own room). */
function PlanSky() {
  const w = SHEET.w * 10;
  const h = SHEET.h * 10;
  const at = (id: RoomId) => ROOMS[id];
  const box = (id: RoomId, pw: number, ph: number) => ({ x: (at(id).x + at(id).w / 2 - SHEET.x) * 10 - pw / 2, y: (at(id).y + at(id).h / 2 - SHEET.y) * 10 - ph / 2 });
  return (
    <svg className="ro-plansky" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden="true" focusable="false">
      {ROOM_ORDER.map((id, i) => {
        const pw = id === 'hall' ? 190 : id === 'bath' ? 150 : 110;
        const ph = id === 'hall' ? 120 : id === 'bath' ? 80 : 110;
        const p = box(id, pw, ph);
        return <Figure key={id} c={CONSTELLATIONS[ROOM_CONSTELLATION[id]]} x={p.x} y={p.y + (id === 'bath' ? -40 : 0)} w={pw} h={ph} seed={700 + i * 40} amp={1.6} starScale={1.4} className={`ro-drift ro-drift-${i + 1}`} />;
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
  for (let i = 0; i < 34; i++) out.push(splat(40 + r() * 520, -38 + r() * 120, 1.6 + r() * 3.4, 860 + i, 4 + Math.floor(r() * 3)));
  return out.join(' ');
})();

function SunChart({ sky, deg, t }: { sky: SevenPm; deg: (n: number) => string; t: TFunction }) {
  const W = 600;
  const yOf = (alt: number) => 96 - alt * 2.7;
  const bands: [number, string][] = [
    [0, t('rooms.max.chartHorizon', { defaultValue: 'Horizon' })],
    [-6, '−6°'],
    [-12, '−12°'],
    [-18, '−18°'],
  ];
  return (
    <svg
      className="ro-sun"
      viewBox={`0 0 ${W} 190`}
      role="img"
      aria-label={t('rooms.max.chartLabel', {
        defaultValue: 'The sun’s height at 19:00 over Göteborg: today {{today}} degrees, on 21 June {{june}}, on 21 December {{dec}}.',
        today: deg(sky.alt),
        june: deg(sky.june),
        dec: deg(sky.december),
      })}
    >
      <path className="ro-sun-sky" d={blobPath({ seed: 811, cx: W / 2, cy: 40, r: 120, aspect: 2.6, roughness: 0.2 })} />
      <path className="ro-sun-stars" d={SUN_STARS} />
      {bands.map(([a, label], i) => (
        <g key={a}>
          <path className={i === 0 ? 'ro-sun-horizon' : 'ro-sun-band'} d={wobbleLine({ seed: 820 + i, x1: 16, y1: yOf(a), x2: W - 16, y2: yOf(a), amp: i === 0 ? 3 : 2, step: 8 })} />
          <text className="ro-sun-label" x={W - 20} y={yOf(a) - 4} textAnchor="end">
            {label}
          </text>
        </g>
      ))}
      <path className="ro-sun-mark" d={splat(110, yOf(sky.june), 9, 841, 7)} />
      <text className="ro-sun-label" x={128} y={yOf(sky.june) + 4}>
        {t('rooms.max.chartJune', { defaultValue: '21 June' })}
      </text>
      <path className="ro-sun-mark" d={splat(470, yOf(sky.december), 9, 842, 7)} />
      <text className="ro-sun-label" x={452} y={yOf(sky.december) + 4} textAnchor="end">
        {t('rooms.max.chartDecember', { defaultValue: '21 December' })}
      </text>
      <g className="ro-sun-today">
        <path className="ro-sun-now" d={splat(300, yOf(sky.alt), 17, 843, 9)} />
        <text className="ro-sun-label ro-sun-label-now" x={300} y={yOf(sky.alt) + (sky.alt > -20 ? 34 : -24)} textAnchor="middle">
          {t('rooms.max.chartToday', { defaultValue: 'Today, {{deg}}°', deg: deg(sky.alt) })}
        </text>
      </g>
    </svg>
  );
}

// ── the page ──────────────────────────────────────────────────────────

const CARD_TONE: Record<RoomId, 'lime' | 'orange' | 'ultra' | 'pink'> = { weighbridge: 'lime', hall: 'orange', bath: 'ultra', patterns: 'pink' };
const CARD_CAP = { weighbridge: 'libra', hall: 'fornax', bath: 'aquarius', patterns: 'patternshop' } as const satisfies Record<RoomId, string>;
const CARD_PIC: Record<RoomId, Pic> = { weighbridge: PICS.libra, hall: PICS.fornax, bath: PICS.aquarius, patterns: PICS.patternshop };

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
  const deg = useCallback((n: number) => new Intl.NumberFormat(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(Math.abs(n)), [lang]);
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
  const frame = useRef(0);
  const full = useRef(false);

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
        apply({ x: g.from.x + (g.to.x - g.from.x) * e, y: g.from.y + (g.to.y - g.from.y) * e, w: g.from.w + (g.to.w - g.from.w) * e, h: g.from.h + (g.to.h - g.from.h) * e });
        if (p >= 1) glide.current = null;
      }
      if (!full.current) return;
      if (bloom.current.pending) {
        bloom.current = { pending: false, at: s };
      }
      // the ink boils at about 15 frames a second; the chosen room's strokes shake loose for a moment, then settle
      frame.current++;
      if (frame.current % 4) return;
      const swell = bloom.current.at >= 0 ? Math.max(0, 1 - (s - bloom.current.at) / 1.6) : 0;
      for (const m of ink.current.values()) {
        const boost = m.room === selRef.current ? 1 + swell * 3.5 : 1;
        m.el.setAttribute('d', inkRect(m.r, m.seed, { t: s * 0.09, amp: m.amp * boost }));
      }
    },
    {
      onStill: () => {
        if (glide.current) apply(glide.current.to);
        glide.current = null;
        resetInk();
      },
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
        const left = r ? ((r.x + r.w / 2 - SHEET.x) / SHEET.w) * w - box.clientWidth / 2 : Math.max(0, ((ROOMS.hall.x - SHEET.x) / SHEET.w) * w - 24);
        const clamped = Math.max(0, Math.min(w - box.clientWidth, left));
        box.scrollTo({ left: rtl ? -(w - box.clientWidth - clamped) : clamped, behavior: tier === 'still' ? 'auto' : 'smooth' });
      }
      return;
    }
    if (tier === 'still') {
      glide.current = null;
      apply(target);
      return;
    }
    glide.current = { from: { ...cur.current }, to: target, start: -1 };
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

  const rooms: { id: RoomId; title: string; body: string; meta: string[]; seats: string }[] = [
    {
      id: 'weighbridge',
      title: t('rooms.bridgeTitle', { defaultValue: 'The weighbridge' }),
      body: t('rooms.bridgeBody', {
        defaultValue:
          'You come in where the lorries did, across a twenty-tonne platform scale that still reads to ten kilograms. Coats are taken here, and a glass of cold birch sap is poured while the table is finished. Fifteen minutes, standing; the bench along the wall is for anyone who would rather not.',
      }),
      meta: [t('rooms.bridgeMeta1', { defaultValue: '15 minutes' }), t('rooms.bridgeMeta2', { defaultValue: 'Step-free from the street' })],
      seats: t('rooms.max.seatsBridge', { defaultValue: 'No table. Everyone stands here for fifteen minutes, with one bench along the wall.' }),
    },
    {
      id: 'hall',
      title: t('rooms.hallTitle', { defaultValue: 'The foundry hall' }),
      body: t('rooms.hallBody', {
        defaultValue:
          'Thirty-one metres by fourteen, under the original roof trusses and the crane rail. Six steel tables, twenty-two chairs, twenty-four bulbs at nine per cent, and one candle on each table, which is most of the light you will eat by. Felt baffles in the trusses mean you hear your own table and none of the others.',
      }),
      meta: [t('rooms.hallMeta1', { defaultValue: '22 covers' }), t('rooms.hallMeta2', { defaultValue: '31 × 14 m' })],
      seats: t('rooms.max.seatsHall', { defaultValue: '{{seats}} chairs at {{tables}} steel tables, seating {{list}}.', seats: hallSeats, tables: HALL_SEATS.length, list }),
    },
    {
      id: 'bath',
      title: t('rooms.bathTitle', { defaultValue: 'The bath' }),
      body: t('rooms.bathBody', {
        defaultValue:
          'Along the north wall, behind glass, the calcium bath is held at 4 °C and every course starts in it. The pass is beside it, 4.8 metres of heated stainless steel, and both can be seen from every chair. This was not the original plan; guests kept getting up to watch.',
      }),
      meta: [t('rooms.bathMeta1', { defaultValue: '4 °C' }), t('rooms.bathMeta2', { defaultValue: 'In view of every chair' })],
      seats: t('rooms.max.seatsBath', { defaultValue: 'No seats. It is in view of every chair in the hall.' }),
    },
    {
      id: 'patterns',
      title: t('rooms.patternsTitle', { defaultValue: 'The pattern shop' }),
      body: t('rooms.patternsBody', {
        defaultValue:
          'The room where the foundry kept its bending templates, two hundred and twelve of them, still hung on the walls in the order they were last used. One steel table for up to ten, the same nine courses, its own candle and its own door to the bath.',
      }),
      meta: [t('rooms.patternsMeta1', { defaultValue: 'Up to 10 guests' }), t('rooms.patternsMeta2', { defaultValue: 'Private' })],
      seats: t('rooms.max.seatsPatterns', { defaultValue: 'One {{len}} m steel table for {{min}} to {{max}} guests.', len: fmt(SHOP_TABLE.w), min: DINING.patterns.min, max: DINING.patterns.max }),
    },
  ];

  const caps = roomsCaptions(t);
  const refs = ['1', '2', '3', '4', '5', '6'];
  const rows = ['A', 'B', 'C', 'D'];
  const band = lightName(sky.light, t);
  const sunToday =
    sky.alt < 0
      ? t('rooms.max.sunBelow', { defaultValue: 'Today at 19:00 the sun is {{deg}}° below the horizon ({{band}}).', deg: deg(sky.alt), band })
      : t('rooms.max.sunAbove', { defaultValue: 'Today at 19:00 the sun is {{deg}}° above the horizon ({{band}}).', deg: deg(sky.alt), band });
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
        <Blob seed={1301} className="ro-b-head-a" />
        <Blob seed={1302} className="ro-b-head-b" rough={0.3} />
        <Blob seed={1303} className="ro-b-head-c" />
        <div className="ro-headsky" aria-hidden="true">
          <svg className="ro-headsky-svg" viewBox="0 0 400 400" focusable="false">
            <path className="ro-headsky-ground" d={blobPath({ seed: 1311, cx: 200, cy: 200, r: 170, roughness: 0.16, spikes: 0.06 })} />
            <Figure c={CONSTELLATIONS.libra} x={40} y={50} w={150} h={130} seed={1321} amp={2} />
            <Figure c={CONSTELLATIONS.aquarius} x={200} y={40} w={170} h={140} seed={1341} amp={2} />
            <Figure c={CONSTELLATIONS.fornax} x={60} y={220} w={140} h={90} seed={1361} amp={2} />
            <Figure c={CONSTELLATIONS.norma} x={230} y={220} w={110} h={120} seed={1381} amp={2} />
          </svg>
        </div>
        <Cut pic={PICS.coeli} className="ro-c-coeli" seed={1401} depth={3} sizes="(max-width: 640px) 44vw, 340px" eager />
        <Cut pic={PICS.urania} className="ro-c-urania" seed={1402} depth={2} sizes="(max-width: 640px) 26vw, 210px" eager />
        <Cut pic={PICS.ant} className="ro-c-ant" seed={1403} depth={4} sizes="(max-width: 640px) 40vw, 310px" eager />
        <Cut pic={PICS.goteborg} className="ro-c-goteborg" seed={1404} depth={1} sizes="(max-width: 640px) 100vw, 900px" eager rough={0.1} />

        <div className="ro-head-text">
          <Field seed={1501} tone="pink" className="ro-kicker-f">
            <p className="ro-kicker">{t('rooms.kicker', { defaultValue: 'The rooms' })}</p>
          </Field>
          <Field seed={1502} tone="lime" className="ro-title-f" tear={1.6}>
            <h1 className="ro-title">{t('rooms.title', { defaultValue: 'Four rooms, one candle each.' })}</h1>
          </Field>
          <Field seed={1503} tone="orange" className="ro-lede-f">
            <p className="ro-lede">
              {t('rooms.lede', {
                defaultValue:
                  'A weighbridge, a hall, a bath and a pattern shop: the order a lorry of steel once moved through the building, and the order you will.',
              })}
            </p>
          </Field>
          <Field seed={1504} tone="violet" className="ro-skynote-f">
            <p className="ro-skynote">{t('rooms.max.headNote', { defaultValue: 'Each room keeps a constellation. Each is drawn here from its real stars.' })}</p>
          </Field>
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
        <Blob seed={1601} className="ro-b-sheet-a" />
        <Blob seed={1602} className="ro-b-sheet-b" rough={0.3} />
        <Cut pic={PICS.foundry} className="ro-c-foundry" seed={1603} depth={2} sizes="(max-width: 640px) 90vw, 900px" />
        <Cut pic={PICS.hevelius} className="ro-c-hevelius" seed={1604} depth={3} sizes="(max-width: 640px) 50vw, 360px" />
        <Cut pic={PICS.crane} className="ro-c-crane" seed={1605} depth={4} sizes="(max-width: 640px) 40vw, 350px" />
        <div className="ro-sheet">
          <span className="ro-sheet-bg" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 1606, tear: 1.4, perSide: 30 }) }} />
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
                  'aria-label': t('rooms.panLabel', { defaultValue: 'Ground floor plan, wider than the screen. Drag or scroll sideways to move along it.' }),
                }
              : {})}
          >
            <div className="ro-plan-holder">
              <PlanSky />
              <Sheet sel={sel} view={viewFor(null)} svgRef={svgRef} reg={reg} t={t} />
            </div>
            {sel ? (
              <button type="button" className="ro-whole" onClick={() => setSel(null)}>
                <span className="ro-btn-shape" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 1607, tear: 7, perSide: 16 }) }} />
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
            <Field seed={1611} tone="orange" className="ro-tb-scale">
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
            <Field seed={1616} tone="lime" className="ro-tb-cell">
              <span className="ro-tb-k">{t('rooms.tbSheet', { defaultValue: 'Sheet' })}</span>
              <span className="ro-tb-v">{t('rooms.tbSheetVal', { defaultValue: 'A-01 · Ground floor · 1:100' })}</span>
            </Field>
            <Field seed={1617} tone="pink" className="ro-tb-cell">
              <span className="ro-tb-k">{t('rooms.tbNote', { defaultValue: 'Note' })}</span>
              <span className="ro-tb-v">{t('rooms.tbNoteVal', { defaultValue: 'Hall as built; other rooms indicative' })}</span>
            </Field>
            <div className="ro-field ro-t-violet ro-tb-cell ro-tb-read" aria-hidden="true">
              <span className="ro-field-bg" style={{ clipPath: jitterPolygonCss({ seed: 1618, tear: 2.2, perSide: 22 }) }} />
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
        <Blob seed={1701} className="ro-b-rooms-a" />
        <Blob seed={1702} className="ro-b-rooms-b" rough={0.32} />
        <Cut pic={PICS.needles} className="ro-c-needles" seed={1703} depth={3} sizes="210px" />
        <ol className="ro-cards">
          {rooms.map((room, i) => {
            const c = CONSTELLATIONS[ROOM_CONSTELLATION[room.id]];
            const notes = roomNotes(room.id, t);
            const top = highestAltitude(c.brightest.dec);
            const pic = CARD_PIC[room.id];
            return (
              <Field key={room.id} as="li" seed={1800 + i * 9} tone={CARD_TONE[room.id]} className={`ro-card ro-card-${i + 1}`} tear={1.8}>
                <div className="ro-card-top">
                  <span className="ro-card-pic" aria-hidden="true">
                    <span className="ro-bob">
                      <img
                        src={srcOf(pic, pic.widths[0]!)}
                        srcSet={pic.widths.map((w) => `${srcOf(pic, w)} ${w}w`).join(', ')}
                        sizes="(max-width: 640px) 60vw, 300px"
                        width={pic.w}
                        height={pic.h}
                        alt=""
                        loading="lazy"
                        decoding="async"
                        style={'cut' in pic && pic.cut ? undefined : { clipPath: polygonCss({ seed: 1810 + i, roughness: 0.16, spikes: 0.04 }) }}
                      />
                    </span>
                  </span>
                  <svg className="ro-card-sky" viewBox="0 0 160 110" aria-hidden="true" focusable="false">
                    <path className="ro-card-sky-ground" d={blobPath({ seed: 1820 + i, cx: 80, cy: 55, r: 46, aspect: 1.5, roughness: 0.22, spikes: 0.06 })} />
                    <Figure c={c} x={12} y={8} w={136} h={94} seed={1830 + i * 20} amp={1.4} />
                  </svg>
                  <span className="ro-card-latin" aria-hidden="true">
                    {c.latin}
                  </span>
                </div>
                <p className="ro-no">{t('rooms.roomNo', { defaultValue: 'Room {{n}} of four', n: i + 1 })}</p>
                <h3 className="ro-card-h">
                  <button type="button" className="ro-pick" aria-pressed={sel === room.id} onClick={() => setSel(sel === room.id ? null : room.id)}>
                    <span className="ro-btn-shape" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 1840 + i, tear: 5, perSide: 18 }) }} />
                    <span className="ro-btn-label">{room.title}</span>
                    <span className="ro-pick-state" aria-hidden="true">
                      {sel === room.id ? '★' : '☆'}
                    </span>
                  </button>
                </h3>
                <p className="ro-body">{room.body}</p>
                <p className="ro-meta">
                  {room.meta.map((m) => (
                    <span key={m}>
                      <bdi>{m}</bdi>
                    </span>
                  ))}
                </p>
                <dl className="ro-facts">
                  <div>
                    <dt>{t('rooms.max.factConstellation', { defaultValue: 'Constellation' })}</dt>
                    <dd>
                      <strong lang="la">{c.latin}</strong>. {notes.why}
                    </dd>
                  </div>
                  <div>
                    <dt>{t('rooms.max.factStar', { defaultValue: 'Its brightest star' })}</dt>
                    <dd>
                      {top >= 0
                        ? t('rooms.max.starClimbs', { defaultValue: '{{star}} climbs at most {{deg}}° over Göteborg.', star: c.brightest.name, deg: deg(top) })
                        : t('rooms.max.starNever', { defaultValue: '{{star}} stays {{deg}}° below Göteborg’s horizon at its highest. It never rises here.', star: c.brightest.name, deg: deg(top) })}
                    </dd>
                  </div>
                  <div>
                    <dt>{t('rooms.max.factAcoustics', { defaultValue: 'Acoustics' })}</dt>
                    <dd>{notes.acoustics}</dd>
                  </div>
                  <div>
                    <dt>{t('rooms.max.factSeats', { defaultValue: 'Seats' })}</dt>
                    <dd>{room.seats}</dd>
                  </div>
                  <div>
                    <dt>{t('rooms.max.factLight', { defaultValue: 'At seven tonight' })}</dt>
                    <dd>
                      <span suppressHydrationWarning>{sunShort}</span> {sky.alt >= 0 ? notes.lightUp : notes.lightDown}
                    </dd>
                  </div>
                  <div>
                    <dt>{t('rooms.max.factHistory', { defaultValue: 'History' })}</dt>
                    <dd>{notes.history}</dd>
                  </div>
                </dl>
                <p className="ro-cap">{caps[CARD_CAP[room.id]]}</p>
              </Field>
            );
          })}
        </ol>
      </section>

      {/* ── seven in the evening ──────────────────────────────────────── */}
      <section className="ro-seven" aria-labelledby="ro-seven-h">
        <span className="ro-sweep" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 1901, tear: 5, perSide: 26 }) }} />
        <Cut pic={PICS.trifid} className="ro-c-trifid" seed={1902} depth={2} sizes="(max-width: 640px) 50vw, 260px" />
        <Cut pic={PICS.arateum} className="ro-c-arateum" seed={1903} depth={4} sizes="(max-width: 640px) 60vw, 560px" />
        <Cut pic={PICS.quartz} className="ro-c-quartz" seed={1904} depth={3} sizes="230px" />
        <Field seed={1905} tone="lime" className="ro-seven-text">
          <p className="ro-kicker">{t('rooms.max.sevenKicker', { defaultValue: 'Seven in the evening' })}</p>
          <h2 id="ro-seven-h" className="ro-h2">
            {t('rooms.max.sevenTitle', { defaultValue: 'The light the rooms open into.' })}
          </h2>
          <p className="ro-seven-today" suppressHydrationWarning>
            {sunToday}
          </p>
          <p>
            {t('rooms.max.sevenYear', {
              defaultValue: 'At 19:00 on 21 June it stands {{june}}° above the horizon; on 21 December, {{dec}}° below.',
              june: deg(sky.june),
              dec: deg(sky.december),
            })}
          </p>
          <p className="ro-method">
            {t('rooms.max.sevenMethod', {
              defaultValue: 'Computed for Gustaf Adolfs torg, 57.71° N, 11.97° E, with NOAA’s solar position equations, in Stockholm time, without refraction.',
            })}
          </p>
        </Field>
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
        <Cut pic={PICS.erdrinde} className="ro-c-erdrinde" seed={2010} depth={1} sizes="(max-width: 640px) 100vw, 960px" rough={0.12} />
        <Cut pic={PICS.arduino} className="ro-c-arduino" seed={2011} depth={3} sizes="(max-width: 640px) 90vw, 820px" />
        <Field seed={2012} tone="pink" className="ro-sched-head">
          <p className="ro-kicker">{t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}</p>
          <h2 id="ro-room" className="ro-h2">
            {t('room.title', { defaultValue: 'The room, scheduled.' })}
          </h2>
          <p className="ro-sched-lede">
            {t('room.lede', {
              defaultValue: 'Everything in the hall was either here in 1963 or chosen to admit that it was not. Nothing is distressed and nothing pretends.',
            })}
          </p>
        </Field>
        <table className="ro-table" role="table">
          <caption className="ro-sr">{t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}</caption>
          <thead role="rowgroup">
            <tr role="row">
              <th scope="col" role="columnheader">{t('room.ref', { defaultValue: 'Ref' })}</th>
              <th scope="col" role="columnheader">{t('room.element', { defaultValue: 'Element' })}</th>
              <th scope="col" role="columnheader">{t('room.spec', { defaultValue: 'Specification' })}</th>
            </tr>
          </thead>
          <tbody role="rowgroup">
            {MATERIAL_REFS.map((ref, i) => {
              const m = materialText(ref, t);
              return (
                <tr key={ref} role="row" className={`ro-row ro-row-${i % 4}`}>
                  <td role="cell" className="ro-ref">
                    {ref}
                  </td>
                  <th scope="row" role="rowheader">
                    {m.element}
                  </th>
                  <td role="cell">{m.spec}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>

      {/* ── closing ─────────────────────────────────────────────────── */}
      <footer className="ro-foot">
        <Blob seed={2101} className="ro-b-foot-a" rough={0.3} />
        <Cut pic={PICS.serpent} className="ro-c-serpent" seed={2102} depth={2} sizes="(max-width: 640px) 70vw, 640px" />
        <svg className="ro-foot-sky" viewBox="0 0 300 200" aria-hidden="true" focusable="false">
          <Figure c={CONSTELLATIONS.norma} x={20} y={20} w={120} h={150} seed={2111} amp={2} starScale={1.3} className="ro-drift ro-drift-2" />
          <Figure c={CONSTELLATIONS.libra} x={150} y={30} w={140} h={140} seed={2131} amp={2} starScale={1.3} className="ro-drift ro-drift-3" />
        </svg>
        <Field seed={2141} tone="ultra" className="ro-closing-f">
          <p className="ro-closing">{t('rooms.closingLine', { defaultValue: 'The pattern shop seats ten.' })}</p>
        </Field>
        <div className="ro-foot-links">
          <RrLink to="/rebar-rutabaga/private-dining" className="ro-btn ro-btn-solid">
            <span className="ro-btn-shape" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 2151, tear: 7, perSide: 16 }) }} />
            <span className="ro-btn-label">{t('rooms.closingPrivate', { defaultValue: 'Private dining' })}</span>
          </RrLink>
          <RrLink to="/rebar-rutabaga/reservations" className="ro-btn">
            <span className="ro-btn-shape" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 2152, tear: 7, perSide: 16 }) }} />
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
  const pts = [...css.matchAll(/(-?[\d.]+)% (-?[\d.]+)%/g)].map((m) => [Number(m[1]) / 100, Number(m[2]) / 100] as const);
  return pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${x.toFixed(4)} ${y.toFixed(4)}`).join('') + 'Z';
}
