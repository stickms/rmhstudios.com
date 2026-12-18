/* eslint-disable jsx-a11y/no-redundant-roles -- the racks lay their table parts out as blocks and grids, which drops the native table semantics in Safari; the explicit roles restore them */
/**
 * The cellar, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Cellar"): a descent
 * read downwards, from the hall's slab to the foundry's old oil store 3.2 metres below, through Göteborg's ground. Soil
 * strata and geological sections at the top, then fossils (ammonites, trilobites), caves and a mine shaft, then
 * Haeckel's deep-sea creatures, anglerfish and the aurora from orbit at the bottom. Ochre and rust at the slab turn to
 * plum and petrol in the clay and to neon cyan, magenta and acid green on black-violet at the store.
 *
 * It keeps everything the plain cellar had: every section prints its own depth and temperature, the fixed gauge tracks
 * both as you go down (added by script, only when motion is allowed), the pairings are the racks you pass (every
 * course's wine and juice, both prices), and the store holds one mark per bottle, 1,400 of them, fully lit until the
 * gauge is there to light it. It adds a layer of ground and a true fact at each depth, a grape, a soil, a juice fruit
 * and a note on every rack, each rack's own depth, and the bottles counted by region. Sources: `sources/cellar.md`.
 *
 * Motion. At rest, CSS: creatures drift and pulse, strata sway, lumpy bubbles rise, captions bob, the deep numbers
 * flicker. On scroll, CSS scroll-driven animations: the title's words sink, pictures ride three parallax depths, racks
 * slide in from alternating sides, layer cards swing in. One `useLiveLoop` drives the gauge (it drops with a little
 * lag, and lights the bottle field as you reach it), reading only `scrollY` and sizes cached by a ResizeObserver.
 * Under Still nothing moves, nothing is hidden, and the gauge is never added. The second pass (cellar-decor.tsx,
 * cellar-spots.ts) lays toned grounds, many more pictures and shapes, and paper behind the text.
 */
import { useEffect, useMemo, useRef } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { JUICE_PAIRING_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { arrowPath, blobPath, jitterPolygonCss, polygonCss, rng, wobbleLine, type Pt } from '@/lib/rebar-rutabaga/organic';
import {
  BOTTLE_REGIONS,
  FIELD_H,
  FIELD_W,
  STORE_DEPTH_M,
  STRATA,
  WATER_DEPTH_M,
  bottleSpecks,
  rackDepth,
  readingAt,
  speckPath,
  tempAtDepth,
  type StratumId,
} from '@/lib/rebar-rutabaga/cellar-strata';
import { courseText, juicePairing } from './copy';
import { cellarCaptions, cellarWords, rackText, regionName, stratumText, type CellarPic } from './cellar-copy';
import { RrLink, useKronor } from './shared';
import { useLiveLoop } from './motion/useLiveLoop';
import { Decos, Grounds, Marks, PathText, Ticker } from './cellar-decor';
import { DOWN, END, HERO, RACKS, WATER } from './cellar-spots';

export { HALL_TEMP_C, STORE_DEPTH_M, STORE_TEMP_C, readingAt } from '@/lib/rebar-rutabaga/cellar-strata';

/** "Riesling, Mosel 2021" -> the name big, the place small. */
function splitPour(s: string): [string, string] {
  const i = s.indexOf(', ');
  return i < 0 ? [s, ''] : [s.slice(0, i), s.slice(i + 2)];
}

const fmtM = (m: number) => `${m.toFixed(1)} m`;

/** A depth line: "2.4 m · 13 °C · The water table". */
function Depth({ m, label, className }: { m: number; label: string; className?: string }) {
  return (
    <p className={`rp-depth rc-depth ${className ?? ''}`}>
      <Field seed={Math.round(m * 100) + 7} tear={6} />
      <span>
        <bdi>{fmtM(m)}</bdi> · <bdi>{tempAtDepth(m)} °C</bdi> · {label}
      </span>
    </p>
  );
}

// ── shapes ───────────────────────────────────────────────────────────────

/** A field's torn outline, on a decorative child: links and focus rings beside it are never clipped. */
function Field({ seed, tear = 2.4, className }: { seed: number; tear?: number; className?: string }) {
  return <span aria-hidden="true" className={`rc-field ${className ?? ''}`} style={{ clipPath: jitterPolygonCss({ seed, tear, perSide: 20 }) }} />;
}

interface Band {
  seed: number;
  /** Top edge, in per cent of the section's height. */
  y: number;
  /** How far the edge wanders, per cent. */
  amp: number;
  fill: 'ochre' | 'rust' | 'umber' | 'cream' | 'cobalt' | 'clay' | 'plum' | 'petrol' | 'night' | 'cyan' | 'magenta' | 'acid' | 'deep';
}

/** One stratum's upper edge: several octaves of seeded waves plus a fixed per-point grit, 52 points across. */
function bandPath(b: Band, t: number): string {
  const r = rng(b.seed);
  const waves = [1.3, 2.9, 6.1, 13.7].map((k, i) => ({ k: k * (0.8 + r() * 0.4), a: [1, 0.55, 0.3, 0.14][i]!, ph: r() * 6.28, sp: (r() - 0.5) * 1.6 }));
  const pts: Pt[] = [];
  for (let i = 0; i <= 52; i++) {
    const x = -2 + (i / 52) * 104;
    let y = 0;
    for (const w of waves) y += w.a * Math.sin((x / 100) * Math.PI * 2 * w.k + w.ph + t * w.sp);
    pts.push([x, b.y + b.amp * (y / 1.6 + (r() - 0.5) * 0.35)]);
  }
  const top = pts.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)}`).join('');
  return `${top}L102 102L-2 102Z`;
}

/** The ground behind a section: bands of clashing colour with wandering edges, swaying together (CSS). */
function Strata({ bands }: { bands: readonly Band[] }) {
  return (
    // the sway on the HTML span, the rest walk on the svg (see Marks in cellar-decor.tsx)
    <span className="rc-strata" aria-hidden="true">
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
        {bands.map((b, i) => (
          <path
            key={b.seed}
            className={`rc-band rc-f-${b.fill}`}
            style={{ '--i': i } as CSSProperties}
            d={bandPath(b, 0)}
          />
        ))}
      </svg>
    </span>
  );
}

/** Lumpy bubbles rising through a section. Each its own outline: never round. */
function Bubbles({ seed, n, tone }: { seed: number; n: number; tone: 'warm' | 'cold' }) {
  const r = rng(seed);
  const list = Array.from({ length: n }, (_, i) => ({
    clip: polygonCss({ seed: seed + i * 13, roughness: 0.2 + r() * 0.12, spikes: 0.06 + r() * 0.06 }),
    size: Math.round(10 + r() * r() * 46),
    x: Math.round(3 + r() * 94),
    y: Math.round(40 + r() * 58),
    dur: (9 + r() * 14).toFixed(1),
    delay: (-r() * 20).toFixed(1),
    dx: Math.round((r() - 0.5) * 80),
  }));
  return (
    <div className={`rc-bubbles rc-bubbles-${tone}`} aria-hidden="true">
      {list.map((b, i) => (
        <span
          key={i}
          className="rc-bubble"
          style={
            {
              clipPath: b.clip,
              inlineSize: b.size,
              blockSize: b.size,
              insetInlineStart: `${b.x}%`,
              insetBlockStart: `${b.y}%`,
              '--dur': `${b.dur}s`,
              '--delay': `${b.delay}s`,
              '--dx': `${b.dx}px`,
            } as CSSProperties
          }
        />
      ))}
    </div>
  );
}

/** A wine bottle drawn by hand: a polygon of many points round the neck, shoulders and body, every one wobbled. */
function bottlePoints(seed: number): Pt[] {
  const r = rng(seed);
  const outline: Pt[] = [
    [44, 2], [56, 2], [56, 8], [55, 30], [58, 38], [66, 46], [70, 56], [70, 96], [64, 99], [36, 99], [30, 96], [30, 56], [34, 46], [42, 38], [45, 30], [44, 8],
  ];
  const out: Pt[] = [];
  for (let i = 0; i < outline.length; i++) {
    const [x1, y1] = outline[i]!;
    const [x2, y2] = outline[(i + 1) % outline.length]!;
    for (let k = 0; k < 6; k++) {
      const f = k / 6;
      out.push([x1 + (x2 - x1) * f + (r() - 0.5) * 2.4, y1 + (y2 - y1) * f + (r() - 0.5) * 2.4]);
    }
  }
  return out;
}

function RackBottle({ seed, className }: { seed: number; className: string }) {
  const d = useMemo(() => bottlePoints(seed).map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('') + 'Z', [seed]);
  return (
    <svg className={`rc-rack-bottle ${className}`} viewBox="0 0 100 100" aria-hidden="true" focusable="false">
      <path d={d} />
    </svg>
  );
}

// ── pictures ─────────────────────────────────────────────────────────────

const DIR = '/rebar-rutabaga/collage/cellar';
/** Each picture: its two output widths, the height of the larger, and whether it is cut out (alpha). */
const PICS: Record<CellarPic, { w: readonly [number, number]; h: number; cut: boolean }> = {
  hamngatan: { w: [380, 760], h: 495, cut: false },
  headframe: { w: [300, 600], h: 384, cut: true },
  grapes: { w: [260, 520], h: 1317, cut: false },
  nautilus: { w: [260, 520], h: 776, cut: true },
  whitescave: { w: [280, 560], h: 641, cut: false },
  mammoth: { w: [300, 600], h: 609, cut: false },
  ammonite: { w: [310, 620], h: 727, cut: false },
  trilobite: { w: [230, 460], h: 894, cut: true },
  trilobite2: { w: [180, 360], h: 495, cut: true },
  crystal: { w: [210, 420], h: 713, cut: false },
  bothnia: { w: [380, 760], h: 490, cut: false },
  aurora: { w: [450, 900], h: 343, cut: false },
  medusa: { w: [310, 620], h: 1456, cut: true },
  siphon: { w: [280, 560], h: 746, cut: true },
  tracho: { w: [300, 600], h: 816, cut: false },
  ophio: { w: [310, 620], h: 651, cut: true },
  ascidia: { w: [280, 560], h: 455, cut: false },
  radiolaria: { w: [260, 520], h: 527, cut: false },
  boxfish: { w: [280, 560], h: 626, cut: false },
  ceratias: { w: [320, 640], h: 282, cut: true },
  caulophryne: { w: [230, 460], h: 487, cut: false },
};

/** A cut-out or blob-masked picture, with its caption on a flat torn tag. The picture itself is decorative. */
function Pic({ name, seed, caption, className, sizes, eager = false }: { name: CellarPic; seed: number; caption: string; className: string; sizes: string; eager?: boolean }) {
  const p = PICS[name];
  const mask = p.cut ? undefined : polygonCss({ seed, roughness: 0.2, spikes: 0.06 });
  return (
    <figure className={`rc-pic rc-p-${name} ${className}`}>
      <span className="rc-pic-move" aria-hidden="true">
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
      <figcaption className="rc-cap">
        <Field seed={seed + 900} tear={2.8} />
        <span>{caption}</span>
      </figcaption>
    </figure>
  );
}

/** A layer of ground: its depth range, its name and a true fact about Göteborg's ground there. */
function Layer({ id, range, seed, className }: { id: StratumId; range: string; seed: number; className?: string }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const s = stratumText(id, t);
  const w = cellarWords(t);
  return (
    <aside className={`rc-layer ${className ?? ''}`} data-stratum={id}>
      <Field seed={seed} tear={3.2} />
      <p className="rc-layer-kicker">
        {w.ground} · <bdi>{range}</bdi>
      </p>
      <h3 className="rc-layer-name">{s.name}</h3>
      <p className="rc-layer-fact">{s.fact}</p>
    </aside>
  );
}

// ── text treatments ─────────────────────────────────────────────────────

/** A long paragraph broken at its sentences, so no run of words is a wall (each fragment set differently). */
function sentences(s: string): string[] {
  const parts = s.split(/(?<=[.!?。؟])\s+/).filter(Boolean);
  return parts.length ? parts : [s];
}

/** A luggage tag: a torn sheet with one clipped corner, for the pairing prices. */
const TAG_CLIP = (() => {
  const r = rng(229);
  const pts: Pt[] = [];
  const j = () => (r() - 0.5) * 1.6;
  for (let i = 0; i <= 12; i++) pts.push([8 + i * 7.6 + j(), j() + 1]);
  for (let i = 1; i <= 6; i++) pts.push([100 + j(), i * 16 + j()]);
  for (let i = 12; i >= 0; i--) pts.push([8 + i * 7.6 + j(), 99 + j()]);
  pts.push([4 + j(), 80 + j()], [0 + j(), 64 + j()], [1 + j(), 40 + j()], [0 + j(), 22 + j()], [4 + j(), 10 + j()]);
  return `polygon(${pts.map(([x, y]) => `${x.toFixed(1)}% ${y.toFixed(1)}%`).join(', ')})`;
})();
const TAG_STRING = wobbleLine({ seed: 230, x1: 0, y1: 30, x2: 118, y2: 8, amp: 4, step: 8 });

/** The margin notes' hand-drawn arrows, pointing back at the pour. */
const NOTE_ARROWS = [0, 1, 2].map((k) => arrowPath({ seed: 340 + k, x1: 96, y1: 14 + k * 8, x2: 8, y2: 40 - k * 6, w: 4, head: 2.6 }));

/** The index card's ruling: a red margin and blue lines, all hand-drawn. */
const CARD_MARGIN = wobbleLine({ seed: 524, x1: 12, y1: 0, x2: 12, y2: 100, amp: 0.6, step: 6 });
const CARD_LINES = Array.from({ length: 6 }, (_, i) => wobbleLine({ seed: 525 + i, x1: 0, y1: 16 + i * 16, x2: 100, y2: 16 + i * 16, amp: 0.5, step: 7 })).join('');

/** The deep card's speech balloon: a lumpy body with a tail down towards the anglerfish. */
const DEEP_BALLOON = (() => {
  const r = rng(532);
  const pts: Pt[] = [];
  const n = 64;
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2;
    const k = 0.9 + 0.07 * Math.sin(a * 3 + 1.3) + 0.04 * Math.sin(a * 7) + (r() - 0.5) * 0.08;
    pts.push([50 + Math.cos(a) * 48 * k, 45 + Math.sin(a) * 45 * k]);
    if (i === Math.round(n * 0.3)) pts.push([30 + r() * 3, 100], [24 + r() * 3, 88]);
  }
  return `polygon(${pts.map(([x, y]) => `${x.toFixed(1)}% ${y.toFixed(1)}%`).join(', ')})`;
})();

// ── the racks ────────────────────────────────────────────────────────────

const RACK_BOTTLE = ['ochre', 'rust', 'cobalt', 'umber', 'plum', 'rust', 'plum', 'petrol', 'umber'] as const;

function Racks() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const cap = cellarCaptions(t);
  const w = cellarWords(t);
  return (
    <section className="rp-cel-sec rc-sec rc-racks-sec" aria-labelledby="rp-pour">
      <div className="rc-back" aria-hidden="true">
        <Strata
          bands={[
            { seed: 201, y: -4, amp: 2, fill: 'rust' },
            { seed: 202, y: 9, amp: 3, fill: 'ochre' },
            { seed: 203, y: 24, amp: 2.5, fill: 'umber' },
            { seed: 204, y: 27, amp: 3, fill: 'rust' },
            { seed: 205, y: 43, amp: 3.5, fill: 'clay' },
            { seed: 206, y: 56, amp: 2, fill: 'cobalt' },
            { seed: 207, y: 59, amp: 3, fill: 'clay' },
            { seed: 208, y: 74, amp: 3.5, fill: 'plum' },
            { seed: 209, y: 88, amp: 2.5, fill: 'petrol' },
          ]}
        />
        <Grounds spots={RACKS.grounds} seed={240} />
        <Marks marks={RACKS.marks} seed={250} />
        <Bubbles seed={210} n={9} tone="warm" />
      </div>
      <Decos spots={RACKS.mid} seed={260} />
      <div className="rc-collage">
        <Pic name="whitescave" seed={211} caption={cap.whitescave} className="rc-d2 rc-drift" sizes="(max-width: 800px) 34vw, 18vw" />
        <Pic name="ammonite" seed={212} caption={cap.ammonite} className="rc-d3 rc-spin" sizes="(max-width: 800px) 38vw, 20vw" />
        <Pic name="trilobite" seed={213} caption={cap.trilobite} className="rc-d1 rc-crawl" sizes="(max-width: 800px) 24vw, 12vw" />
        <Pic name="crystal" seed={214} caption={cap.crystal} className="rc-d2 rc-pulse" sizes="(max-width: 800px) 22vw, 11vw" />
        <Pic name="mammoth" seed={215} caption={cap.mammoth} className="rc-d3 rc-drift" sizes="(max-width: 800px) 36vw, 18vw" />
        <Pic name="trilobite2" seed={216} caption={cap.trilobite2} className="rc-d1 rc-crawl" sizes="(max-width: 800px) 18vw, 9vw" />
      </div>
      <Decos spots={RACKS.fore} seed={270} fore />

      <div className="rc-front">
        <Depth m={0.4} label={t('cellar.depthRacks', { defaultValue: 'The first racks' })} />
        <div className="rc-racks-head">
          <Field seed={221} tear={2} />
          <h2 id="rp-pour" className="rp-h2 rc-h2">
            {t('cellar.pourTitle', { defaultValue: 'Eight pours for nine courses.' })}
          </h2>
          <p className="rp-lede">
            {t('cellar.pourLede', {
              defaultValue:
                'The birch caviar is served with nothing, because anything would be in the way. Every other course has one glass, poured at the table, about 70 ml.',
            })}
          </p>
        </div>
        <Layer id="crust" range="0.4–1.2 m" seed={222} className="rc-layer-crust" />

        <table className="rp-racks rc-racks" role="table">
          <caption className="rc-tag">
            <span aria-hidden="true" className="rc-field rc-tag-field" style={{ clipPath: TAG_CLIP }} />
            <span aria-hidden="true" className="rc-tag-hole" style={{ clipPath: polygonCss({ seed: 226, roughness: 0.3, spikes: 0.1, points: 24 }) }} />
            <svg className="rc-tag-string" viewBox="0 0 120 40" aria-hidden="true" focusable="false">
              <path d={TAG_STRING} />
            </svg>
            <span>
              {t('cellar.cardCaption', {
                defaultValue: 'Wine pairing {{wine}} a guest; juice pairing {{juice}}, pressed and fermented in the kitchen.',
                wine: kr(WINE_PAIRING_SEK),
                juice: kr(JUICE_PAIRING_SEK),
              })}
            </span>
          </caption>
          <thead role="rowgroup">
            <tr role="row">
              <th scope="col" role="columnheader">
                {t('cellar.colCourse', { defaultValue: 'Course' })}
              </th>
              <th scope="col" role="columnheader">
                {t('cellar.colWine', { defaultValue: 'Wine' })}
              </th>
              <th scope="col" role="columnheader">
                {t('cellar.colJuice', { defaultValue: 'Juice' })}
              </th>
              <th scope="col" role="columnheader">
                {w.colNote}
              </th>
            </tr>
          </thead>
          <tbody role="rowgroup">
            {COURSES.map((c, i) => {
              const text = courseText(c.id, t);
              const rack = rackText(c.id, t);
              const none = c.id === 'birch-caviar';
              const [wine, place] = splitPour(text.pairing);
              const d = rackDepth(i);
              return (
                <tr key={c.id} role="row" className={`rc-rack rc-rack-${i % 3}`} data-rack={c.id} style={{ '--i': i } as CSSProperties}>
                  <th scope="row" role="rowheader" className="rp-rack-course">
                    <span className="rc-rack-field" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 300 + i, tear: 1.6, perSide: 24 }) }} />
                    <RackBottle seed={330 + i} className={`rc-bottle-${RACK_BOTTLE[i]}`} />
                    <span className="rp-rack-no" aria-hidden="true">
                      {String(c.no).padStart(2, '0')}
                    </span>
                    <span className="rc-rack-depth">
                      <bdi>{fmtM(d)}</bdi> · <bdi>{tempAtDepth(d)} °C</bdi>
                    </span>
                    <RrLink to={`/rebar-rutabaga/menu/${c.id}`}>{text.name}</RrLink>
                  </th>
                  <td role="cell" className="rp-rack-wine" data-none={none ? 'true' : 'false'}>
                    <span className="rp-pour">{wine}</span>
                    {place ? <span className="rp-place">{place}</span> : null}
                    <span className="rc-facet">
                      <b>{w.grape}</b> {rack.grape}
                    </span>
                    <span className="rc-facet">
                      <b>{w.soil}</b> {rack.soil}
                    </span>
                  </td>
                  <td role="cell" className="rp-rack-juice">
                    <span className="rp-pour rp-pour-juice">{juicePairing(c.id, t)}</span>
                    <span className="rc-facet">
                      <b>{w.fruit}</b> {rack.fruit}
                    </span>
                  </td>
                  <td role="cell" className="rc-rack-note">
                    <svg className="rc-note-arrow" viewBox="0 0 100 60" aria-hidden="true" focusable="false">
                      <path d={NOTE_ARROWS[i % NOTE_ARROWS.length]} />
                    </svg>
                    <span>{rack.note}</span>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <Layer id="clay" range={`1.2–${WATER_DEPTH_M.toFixed(1)} m`} seed={224} className="rc-layer-clay" />
        <p className="rc-aside rc-aside-shells rc-balloon">
          <span aria-hidden="true" className="rc-field" style={{ clipPath: polygonCss({ seed: 225, roughness: 0.16, spikes: 0.05, points: 90 }) }} />
          <span aria-hidden="true" className="rc-balloon-lump rc-lump-1" style={{ clipPath: polygonCss({ seed: 227, roughness: 0.3, spikes: 0.08, points: 30 }) }} />
          <span aria-hidden="true" className="rc-balloon-lump rc-lump-2" style={{ clipPath: polygonCss({ seed: 228, roughness: 0.3, spikes: 0.08, points: 30 }) }} />
          <span>{w.shells}</span>
        </p>
      </div>
    </section>
  );
}

// ── the water table ──────────────────────────────────────────────────────

function Water() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = cellarCaptions(t);
  const w = cellarWords(t);
  return (
    <section className="rp-cel-sec rc-sec rc-water" aria-labelledby="rc-water">
      <div className="rc-back" aria-hidden="true">
        <Strata
          bands={[
            { seed: 401, y: -4, amp: 2, fill: 'petrol' },
            { seed: 402, y: 18, amp: 4, fill: 'cobalt' },
            { seed: 403, y: 35, amp: 3, fill: 'cyan' },
            { seed: 404, y: 38, amp: 3.5, fill: 'petrol' },
            { seed: 405, y: 62, amp: 4, fill: 'plum' },
            { seed: 406, y: 84, amp: 3, fill: 'night' },
          ]}
        />
        <Grounds spots={WATER.grounds} seed={440} />
        <Marks marks={WATER.marks} seed={450} />
        <Bubbles seed={410} n={11} tone="cold" />
      </div>
      <Decos spots={WATER.mid} seed={460} />
      <div className="rc-collage">
        <Pic name="bothnia" seed={411} caption={cap.bothnia} className="rc-d2 rc-drift" sizes="(max-width: 800px) 56vw, 30vw" />
        <Pic name="medusa" seed={412} caption={cap.medusa} className="rc-d3 rc-pulse" sizes="(max-width: 800px) 34vw, 17vw" />
        <Pic name="siphon" seed={413} caption={cap.siphon} className="rc-d1 rc-spin" sizes="(max-width: 800px) 30vw, 15vw" />
        <Pic name="ophio" seed={414} caption={cap.ophio} className="rc-d2 rc-spin" sizes="(max-width: 800px) 30vw, 14vw" />
      </div>
      <Decos spots={WATER.fore} seed={470} fore />
      <div className="rc-front">
        <Depth m={WATER_DEPTH_M} label={w.waterKicker} />
        <div className="rc-water-text">
          <Field seed={421} tear={2.4} />
          <h2 id="rc-water" className="rp-h2 rc-h2">
            {w.waterTitle}
          </h2>
          <p className="rp-body">{w.waterBody}</p>
        </div>
        <Layer id="water" range={`${WATER_DEPTH_M.toFixed(1)}–${STORE_DEPTH_M.toFixed(1)} m`} seed={422} className="rc-layer-water" />
        <p className="rc-aside rc-aside-rule">
          <Field seed={423} tear={3} />
          <span>{w.waterRule}</span>
        </p>
        <p className="rc-aside rc-aside-shore">
          <Field seed={424} tear={3} />
          <span>{w.shoreline}</span>
        </p>
      </div>
    </section>
  );
}

// ── the oil store ────────────────────────────────────────────────────────

function BottleField() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const w = cellarWords(t);
  const specks = useMemo(() => bottleSpecks(), []);
  const nf = new Intl.NumberFormat(i18n.language || 'en');
  const sample = (id: (typeof BOTTLE_REGIONS)[number]['id']) => {
    const s = specks.find((x) => x.region === id)!;
    let x = 0;
    let y = 0;
    let minX = 0;
    let minY = 0;
    let maxX = 0;
    let maxY = 0;
    for (const [dx, dy] of s.steps) {
      x += dx;
      y += dy;
      minX = Math.min(minX, x);
      minY = Math.min(minY, y);
      maxX = Math.max(maxX, x);
      maxY = Math.max(maxY, y);
    }
    const pad = 2;
    const d = `M0 0${s.steps.map(([dx, dy]) => `l${dx} ${dy}`).join('')}z`;
    return { d, vb: `${minX - pad} ${minY - pad} ${maxX - minX + pad * 2} ${maxY - minY + pad * 2}` };
  };
  return (
    <figure className="rp-bottles-fig rc-bottles-fig">
      <div className="rc-bottles-ground" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 611, tear: 2.4, perSide: 24 }) }} />
      <div className="rc-bottles" role="img" aria-label={w.bottlesLabel}>
        <svg className="rc-bottles-svg" viewBox={`-12 -12 ${FIELD_W + 24} ${FIELD_H + 24}`} aria-hidden="true" focusable="false">
          {BOTTLE_REGIONS.flatMap((r) =>
            ([0, 1] as const).map((tone) => <path key={`${r.id}-${tone}`} fill={r.fill[tone]} d={speckPath(specks, r.id, tone)} />),
          )}
        </svg>
      </div>
      <figcaption>
        <Field seed={612} tear={3} />
        <span>
          {w.bottlesCaption} {t('cellar.bottlesCaption', { defaultValue: 'One dot for each bottle. 35 × 40.' })}
        </span>
      </figcaption>
      <div className="rc-regions-box">
        <Field seed={613} tear={2.2} />
        <PathText as="h3" className="rc-regions-title" text={w.regionsTitle} seed={614} />
        <ul className="rc-regions">
          {BOTTLE_REGIONS.map((r) => {
            const s = sample(r.id);
            return (
              <li key={r.id} data-region={r.id}>
                <svg className="rc-region-speck" viewBox={s.vb} aria-hidden="true" focusable="false">
                  <path d={s.d} fill={r.fill[0]} />
                </svg>
                <span className="rc-region-name">{regionName(r.id, t)}</span>
                <span className="rc-region-n">{nf.format(r.n)}</span>
              </li>
            );
          })}
        </ul>
        <p className="rc-regions-note">{w.regionsNote}</p>
      </div>
    </figure>
  );
}

function Downstairs() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const cap = cellarCaptions(t);
  const w = cellarWords(t);
  const facts = [
    [t('cellar.factBottles', { defaultValue: 'Bottles' }), new Intl.NumberFormat(i18n.language || 'en').format(1400)],
    [t('cellar.factTemp', { defaultValue: 'Temperature' }), '11 °C'],
    [t('cellar.factDepth', { defaultValue: 'Below the slab' }), '3.2 m'],
    [t('cellar.factGlass', { defaultValue: 'By the glass' }), t('cellar.factGlassValue', { defaultValue: 'Twelve, changed weekly' })],
    [
      t('cellar.factCorkage', { defaultValue: 'Your own bottle' }),
      t('cellar.factCorkageValue', { defaultValue: '{{price}}, one bottle per table', price: kr(450) }),
    ],
  ] as const;
  return (
    <section className="rp-cel-sec rc-sec rp-cel-down rc-down" aria-labelledby="rp-down">
      <div className="rc-back" aria-hidden="true">
        <Strata
          bands={[
            { seed: 501, y: -4, amp: 2, fill: 'night' },
            { seed: 502, y: 22, amp: 3, fill: 'deep' },
            { seed: 503, y: 41, amp: 2, fill: 'magenta' },
            { seed: 504, y: 43, amp: 3, fill: 'night' },
            { seed: 505, y: 70, amp: 3, fill: 'acid' },
            { seed: 506, y: 72, amp: 3.5, fill: 'deep' },
            { seed: 507, y: 90, amp: 2.5, fill: 'night' },
          ]}
        />
        <Grounds spots={DOWN.grounds} seed={540} />
        <Marks marks={DOWN.marks} seed={550} />
        <Bubbles seed={510} n={12} tone="cold" />
        <span className="rc-deep-n" aria-hidden="true">
          3.2
        </span>
      </div>
      <div className="rc-collage">
        <Pic name="aurora" seed={511} caption={cap.aurora} className="rc-d1 rc-drift" sizes="(max-width: 800px) 80vw, 44vw" />
        <Pic name="tracho" seed={512} caption={cap.tracho} className="rc-d3 rc-pulse rc-glow" sizes="(max-width: 800px) 34vw, 17vw" />
        <Pic name="radiolaria" seed={513} caption={cap.radiolaria} className="rc-d2 rc-spin rc-glow" sizes="(max-width: 800px) 30vw, 15vw" />
        <Pic name="ascidia" seed={514} caption={cap.ascidia} className="rc-d1 rc-pulse" sizes="(max-width: 800px) 34vw, 17vw" />
        <Pic name="boxfish" seed={515} caption={cap.boxfish} className="rc-d3 rc-drift" sizes="(max-width: 800px) 30vw, 15vw" />
        <Pic name="ceratias" seed={516} caption={cap.ceratias} className="rc-d2 rc-swim rc-glow" sizes="(max-width: 800px) 46vw, 24vw" />
        <Pic name="caulophryne" seed={517} caption={cap.caulophryne} className="rc-d1 rc-pulse rc-glow" sizes="(max-width: 800px) 28vw, 13vw" />
      </div>
      <Decos spots={DOWN.mid} seed={560} />
      <Decos spots={DOWN.fore} seed={570} fore />
      <div className="rc-front">
        <Depth m={STORE_DEPTH_M} label={t('cellar.depthStore', { defaultValue: 'The oil store' })} />
        <div className="rp-down-grid rc-down-grid">
          <div className="rc-down-text">
            <div className="rc-down-copy">
              <Field seed={521} tear={2} />
              <h2 id="rp-down" className="rp-h2 rc-h2">
                {t('cellar.downTitle', { defaultValue: 'The foundry’s oil store.' })}
              </h2>
              <div className="rc-frags">
                <span className="rc-flow" aria-hidden="true">
                  <img src="/rebar-rutabaga/collage/cellar/fishlamp-180.webp" srcSet="/rebar-rutabaga/collage/cellar/fishlamp-180.webp 180w, /rebar-rutabaga/collage/cellar/fishlamp-360.webp 360w" sizes="160px" width={360} height={277} alt="" loading="lazy" decoding="async" />
                </span>
                {sentences(
                  t('cellar.downBody', {
                    defaultValue:
                      'The foundry kept its cutting oil in a concrete pit under the weighbridge, which holds eleven degrees all year without a compressor. It took four months to get the smell out. Now it holds 1,400 bottles, mostly the cool, high-acid wines that stand up to a sphere: Mosel, Jura, Chablis, the Loire, the northern Rhône.',
                  }),
                ).map((frag, i) => (
                  <p key={i} className={`rp-body rc-frag rc-frag-${i % 4}`}>
                    {frag}
                  </p>
                ))}
              </div>
              <p className="rp-body">
                {t('cellar.downBody2', {
                  defaultValue:
                    'Non-drinkers are not an afterthought: the juice pairing is made in the kitchen that afternoon, from the same producers as the food.',
                })}
              </p>
            </div>
            <div className="rc-facts-box rc-card">
              <Field seed={522} tear={1.2} />
              <svg className="rc-card-rules" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                <path className="rc-card-margin" d={CARD_MARGIN} />
                <path className="rc-card-lines" d={CARD_LINES} />
              </svg>
              <dl className="rp-facts rc-facts">
                {facts.map(([k, v]) => (
                  <div key={k}>
                    <dt>{k}</dt>
                    <dd>{v}</dd>
                  </div>
                ))}
              </dl>
            </div>
            <Layer id="store" range={fmtM(STORE_DEPTH_M)} seed={523} className="rc-layer-store" />
          </div>
          <BottleField />
        </div>
        <div className="rc-under">
          <Layer id="rock" range={w.rockDepth} seed={531} className="rc-layer-rock" />
          <div className="rc-deep rc-balloon">
            <span aria-hidden="true" className="rc-field" style={{ clipPath: DEEP_BALLOON }} />
            <PathText as="h3" className="rc-deep-title" text={w.deepTitle} seed={533} />
            <p>{w.deepBody}</p>
          </div>
        </div>
      </div>
    </section>
  );
}

// ── the gauge ────────────────────────────────────────────────────────────

const GAUGE_MARKS = [0, 0.5, 1, 1.5, 2, 2.5, 3, STORE_DEPTH_M];

function Gauge() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const w = cellarWords(t);
  const spine = useMemo(() => wobbleLine({ seed: 701, x1: 10, y1: 0, x2: 10, y2: 1000, amp: 3, step: 12 }), []);
  const ticks = useMemo(
    () => Array.from({ length: 33 }, (_, i) => wobbleLine({ seed: 720 + i, x1: 10, y1: (i / 32) * 1000, x2: i % 5 === 0 ? 34 : 22, y2: (i / 32) * 1000 + 1.5, amp: 1.2 })).join(''),
    [],
  );
  const bob = useMemo(() => blobPath({ seed: 760, cx: 20, cy: 20, r: 12, roughness: 0.3, spikes: 0.14 }), []);
  return (
    <aside className="rp-gauge rc-gauge" aria-hidden="true">
      <div className="rp-gauge-ruler rc-gauge-ruler">
        <svg className="rc-gauge-svg" viewBox="0 0 40 1000" preserveAspectRatio="none" focusable="false">
          <path className="rc-gauge-spine" d={spine} />
          <path className="rc-gauge-ticks" d={ticks} />
        </svg>
        <span className="rp-gauge-mark rc-gauge-bob">
          <svg viewBox="0 0 40 40" focusable="false">
            <path d={bob} />
          </svg>
        </span>
        {GAUGE_MARKS.map((m) => (
          <span key={m} className="rp-gauge-n" style={{ insetBlockStart: `${(m / STORE_DEPTH_M) * 100}%` }}>
            {m.toFixed(1)}
          </span>
        ))}
      </div>
      <p className="rp-gauge-read rc-gauge-read">
        <span className="rc-gauge-k">{w.gaugeDepth}</span>
        <bdi>
          <b data-depth>0.0</b> m
        </bdi>
        <span className="rc-gauge-k">{w.gaugeTemp}</span>
        <bdi>
          <b data-temp>19</b> °C
        </bdi>
      </p>
    </aside>
  );
}

// ── the page ─────────────────────────────────────────────────────────────

export function CellarPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = cellarCaptions(t);
  const root = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  /** Sizes cached by a ResizeObserver, so a frame reads only `scrollY` and `innerHeight`. */
  const geo = useRef<{
    top: number;
    h: number;
    figTop: number;
    figH: number;
    ready: boolean;
    bob?: HTMLElement | null;
    bottles?: HTMLElement | null;
  }>({
    top: 0,
    h: 1,
    figTop: 0,
    figH: 1,
    ready: false,
  });
  const state = useRef({ p: -1, shown: 0, lit: -1, depth: '', temp: '' });

  // The gauge: one loop while the descent is on screen. The bob follows the true depth with a short lag, so it drops
  // and settles; the readouts change only when the rounded value does; the bottle field lights from the top as it
  // comes into view.
  const tier = useLiveLoop(
    wrap,
    (_sec, dt) => {
      const el = root.current;
      const g = geo.current;
      if (!el || !g.ready || el.dataset.live !== 'true') return;
      const y = window.scrollY;
      const vh = window.innerHeight;
      const p = Math.min(1, Math.max(0, (y - g.top) / Math.max(1, g.h - vh)));
      const s = state.current;
      s.shown += (p - s.shown) * Math.min(1, dt * 7 || 1);
      // The two values are written on the only elements that read them, not on the page: a custom property set on
      // the page restyles every element under it, each frame of a scroll (measured: about 0.8 s of every second).
      const bob = (g.bob ??= el.querySelector<HTMLElement>('.rc-gauge-bob'));
      const bottles = (g.bottles ??= el.querySelector<HTMLElement>('.rc-bottles'));
      if (Math.abs(s.shown - s.p) > 0.0004) {
        s.p = s.shown;
        bob?.style.setProperty('--pd', s.shown.toFixed(4));
      }
      const r = readingAt(p);
      const depth = r.depth.toFixed(1);
      const temp = String(r.temp);
      if (depth !== s.depth) {
        s.depth = depth;
        const n = el.querySelector('[data-depth]');
        if (n) n.textContent = depth;
      }
      if (temp !== s.temp) {
        s.temp = temp;
        const n = el.querySelector('[data-temp]');
        if (n) n.textContent = temp;
      }
      const lit = Math.min(1, Math.max(0, (y + vh * 0.85 - g.figTop) / (g.figH * 0.9)));
      if (Math.abs(lit - s.lit) > 0.002) {
        s.lit = lit;
        bottles?.style.setProperty('--lit', lit.toFixed(3));
      }
      // the bob still catching up with the depth: stay on every frame until it settles, then sleep until the next scroll
      return Math.abs(p - s.shown) > 0.0004;
    },
    {
      onStill: () => {
        const el = root.current;
        if (!el) return;
        geo.current.bob?.style.removeProperty('--pd');
        geo.current.bottles?.style.removeProperty('--lit');
        state.current = { p: -1, shown: 0, lit: -1, depth: '', temp: '' };
      },
      scroll: true,
    },
  );

  // The gauge is added only when motion is allowed; the sections carry their own printed depth under Still.
  useEffect(() => {
    const el = root.current;
    const w = wrap.current;
    if (!el || !w || tier === 'still') return;
    el.dataset.live = 'true';
    const measure = () => {
      const y = window.scrollY;
      const box = w.getBoundingClientRect();
      const fig = el.querySelector<HTMLElement>('.rc-bottles');
      const fb = fig?.getBoundingClientRect();
      geo.current = {
        ...geo.current,
        top: box.top + y,
        h: box.height,
        figTop: fb ? fb.top + y : box.bottom + y,
        figH: fb ? fb.height : 1,
        ready: true,
      };
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(w);
    window.addEventListener('resize', measure, { passive: true });
    return () => {
      ro.disconnect();
      window.removeEventListener('resize', measure);
      delete el.dataset.live;
      geo.current.ready = false;
    };
  }, [tier]);

  const title = t('cellar.h1', { defaultValue: 'Three metres down, where it stays eleven degrees.' });
  const words = title.split(' ');

  return (
    <div className="rp-page rp-p-cellar" ref={root}>
      <div className="rp-cel-wrap" ref={wrap}>
        <Gauge />

        <div className="rp-cel-body">
          <header className="rp-cel-hero rc-sec rc-hero">
            <div className="rc-back" aria-hidden="true">
              <Strata
                bands={[
                  { seed: 101, y: -4, amp: 2, fill: 'ochre' },
                  { seed: 102, y: 20, amp: 4, fill: 'rust' },
                  { seed: 103, y: 34, amp: 3, fill: 'cobalt' },
                  { seed: 104, y: 37, amp: 3.5, fill: 'ochre' },
                  { seed: 105, y: 63, amp: 4, fill: 'umber' },
                  { seed: 106, y: 66, amp: 3, fill: 'rust' },
                  { seed: 107, y: 86, amp: 3, fill: 'ochre' },
                ]}
              />
              <Grounds spots={HERO.grounds} seed={170} eager />
              <Marks marks={HERO.marks} seed={180} />
              <Bubbles seed={110} n={7} tone="warm" />
              <span className="rc-deep-n rc-deep-n-top" aria-hidden="true">
                0.0
              </span>
            </div>
            <div className="rp-slab rc-slab">
              <span className="rc-slab-ground" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 120, tear: 9, perSide: 30 }) }} />
              <span className="rc-slab-label">
                <Field seed={121} tear={6} />
                <span>
                  {t('cellar.slabCaption', { defaultValue: "The hall's slab" })}, <bdi>0.0 m</bdi>
                </span>
              </span>
            </div>
            <div className="rc-collage rc-collage-hero">
              <Pic name="hamngatan" seed={131} caption={cap.hamngatan} className="rc-d2 rc-drift" eager sizes="(max-width: 800px) 60vw, 28vw" />
              <Pic name="headframe" seed={132} caption={cap.headframe} className="rc-d1 rc-sway" sizes="(max-width: 800px) 50vw, 24vw" />
              <Pic name="grapes" seed={133} caption={cap.grapes} className="rc-d3 rc-sway" sizes="(max-width: 800px) 22vw, 11vw" />
              <Pic name="nautilus" seed={134} caption={cap.nautilus} className="rc-d2 rc-pulse" sizes="(max-width: 800px) 26vw, 13vw" />
            </div>
            <Decos spots={HERO.mid} seed={190} />
            <Decos spots={HERO.fore} seed={195} fore />
            <div className="rp-cel-hero-grid rc-hero-grid">
              <div className="rp-cel-hero-text rc-hero-text">
                <Depth m={0} label={t('cellar.depthSlab', { defaultValue: 'The hall’s slab' })} />
                <h1 className="rp-title rc-title">
                  <Field seed={141} tear={2.2} />
                  <span className="rc-title-words">
                    {words
                      .map((wd, i) => (
                        <span key={i} className="rc-word" style={{ '--i': i, '--rot': `${((i * 41) % 15) - 7}deg` } as CSSProperties}>
                          {wd}
                        </span>
                      ))
                      .flatMap((el, i) => (i < words.length - 1 ? [el, ' '] : [el]))}
                  </span>
                </h1>
                <p className="rp-lede rc-lede">
                  <Field seed={142} tear={2.6} />
                  <span>
                    {t('cellar.lede', {
                      defaultValue:
                        'Two pairings, poured course by course: one from the cellar under the weighbridge, one pressed and fermented in the kitchen. Both are optional; neither is an afterthought.',
                    })}
                  </span>
                </p>
              </div>
              <figure className="rp-vault rc-vault">
                <span className="rc-vault-move">
                  <img
                    src="/images/rebar-rutabaga/cellar-vault-1600.webp"
                    width={1600}
                    height={1000}
                    alt={t('cellar.vaultAlt', {
                      defaultValue: 'A barrel-vaulted stone cellar with one small window letting in daylight.',
                    })}
                    style={{ clipPath: polygonCss({ seed: 150, roughness: 0.16, spikes: 0.05 }) }}
                    suppressHydrationWarning
                  />
                </span>
                <figcaption className="rc-cap">
                  <Field seed={151} tear={3} />
                  <span>{t('cellar.vaultCaption', { defaultValue: 'A stone vault, not ours.' })}</span>
                </figcaption>
              </figure>
            </div>
            <Layer id="fill" range="0.0–0.4 m" seed={160} className="rc-layer-fill" />
          </header>

          <Ticker items={STRATA.map((st) => `${st.to === null ? cellarWords(t).rockDepth : st.from === st.to ? `${st.from.toFixed(1)} m` : `${st.from.toFixed(1)}–${st.to.toFixed(1)} m`} · ${stratumText(st.id, t).name}`)} />

          <Racks />
          <Water />
          <Downstairs />
        </div>
      </div>

      <footer className="rp-cel-end rc-end">
        <div className="rc-back" aria-hidden="true">
          <Strata
            bands={[
              { seed: 801, y: -4, amp: 2, fill: 'night' },
              { seed: 802, y: 46, amp: 6, fill: 'deep' },
            ]}
          />
          <Grounds spots={END.grounds} seed={840} />
          <Marks marks={END.marks} seed={850} />
        </div>
        <Decos spots={END.mid} seed={860} />
        <p className="rp-closing rc-closing">
          <Field seed={811} tear={3} />
          <span>{t('cellar.closingLine', { defaultValue: 'The first glass is birch sap, and it is on the house.' })}</span>
        </p>
        <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid rc-btn">
          <Field seed={812} tear={8} className="rc-btn-field" />
          <span>{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
        </RrLink>
      </footer>
    </div>
  );
}
