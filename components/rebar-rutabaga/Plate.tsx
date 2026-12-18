/**
 * The calibration plate: the nine spheres at the size they arrive (1 mm = 3.78 CSS px, the 96 dpi reference pixel),
 * standing on a millimetre ruler, which you can re-sort by running order, by diameter or by serving temperature.
 *
 * Maximalist redesign (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Menu"): nothing here is
 * a circle or a ruled line. Each sphere is a lumpy blob whose outline wanders a few per cent round its measured
 * diameter; the ruler, the ground line, the calliper and every tick are hand-drawn strokes of many short steps
 * (`lib/rebar-rutabaga/organic.ts`). The technique of each sphere is still drawn as a fill (solid, skin, hatch, specks,
 * bubbles, stipple), now scattered by hand per disc rather than tiled, and carries a colour too; the one on the sign is
 * tangerine and keeps its label. A vernier (a native range input) opens a calliper at true size and names the courses
 * within a millimetre of it. Every disc is a link to its course. A table row and its disc ring together.
 *
 * Motion: sorting moves the discs by CSS transform transitions (500 ms, 30 ms stagger). At rest the ruler, the ground
 * line and the sphere skins boil: `useLiveLoop` redraws those paths 12 times a second (a boil drawn on threes) while the plate is on
 * screen, on the full tier only (lite and Still keep the drawn pose). Cost: 11 path strings per redraw, about 0.3 ms, 12 times a second.
 */
import { useId, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import type { Course, Technique } from '@/lib/rebar-rutabaga/menu';
import { blobPath, jitterPolygonCss, rng, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { courseText, techniqueText } from './copy';
import { useLiveLoop } from './motion/useLiveLoop';
import { RrLink } from './shared';

export const PLATE_PX_PER_MM = 3.78;
const PX = PLATE_PX_PER_MM;
const GAP = 14;
const PAD = 28;
const BASE = 340;
const W = 928;
const H = 448;
/** Sorted by order or diameter the discs stand on the ruler and the plate's empty top is cropped; by temperature it opens. */
const CLIP: Record<PlateMode, number> = { order: 306, diameter: 306, temp: H };
const TEMP_PX = 3.9;
const RULER_MM = Math.floor((W - 2 * PAD) / PX);
const RULER_END = PAD + RULER_MM * PX;

export type PlateMode = 'order' | 'diameter' | 'temp';
export const MODES: readonly PlateMode[] = ['order', 'diameter', 'temp'];

export interface Placed {
  id: Course['id'];
  x: number;
  y: number;
  r: number;
}

/** Where each disc sits for a sort: centre coordinates in plate pixels. Exported for the test. */
export function layoutPlate(mode: PlateMode, courses: readonly Course[] = COURSES): Placed[] {
  const pack = (list: readonly Course[]): Placed[] => {
    let x = PAD;
    return list.map((c) => {
      const r = (c.diameterMm * PX) / 2;
      const p = { id: c.id, x: x + r, y: BASE - r, r };
      x += 2 * r + GAP;
      return p;
    });
  };
  if (mode === 'order') return pack(courses);
  if (mode === 'diameter') {
    const sorted = pack([...courses].sort((a, b) => a.diameterMm - b.diameterMm));
    return courses.map((c) => sorted.find((p) => p.id === c.id)!);
  }
  const slot = (W - 2 * PAD) / courses.length;
  return courses.map((c, i) => ({ id: c.id, x: PAD + slot * (i + 0.5), y: BASE - 8 - c.tempC * TEMP_PX, r: (c.diameterMm * PX) / 2 }));
}

/** Courses whose diameter is within `tol` mm of `mm`. */
export function nearDiameter(mm: number, tol = 1, courses: readonly Course[] = COURSES): Course[] {
  return courses.filter((c) => Math.abs(c.diameterMm - mm) <= tol);
}

const TECHNIQUES: readonly Technique[] = ['direct', 'reverse', 'frozen-reverse', 'fluid-gel', 'espuma', 'aerogel'];

/** The ink each technique is drawn in, on the turquoise plate (all at 4.5:1 or more against it). */
const TECH_INK: Record<Technique, string> = {
  direct: 'var(--m-ink)',
  reverse: 'var(--m-plum)',
  'frozen-reverse': 'var(--m-teal)',
  'fluid-gel': 'var(--m-ink)',
  espuma: 'var(--m-plum)',
  aerogel: 'var(--m-ink)',
};

const r2 = (n: number) => Math.round(n * 100) / 100;

/** A speck: an irregular polygon of nine points, never a dot. */
function speck(next: () => number, x: number, y: number, s: number): string {
  const n = 9;
  let d = '';
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2 + next() * 0.4;
    const rr = s * (0.55 + next() * 0.7);
    d += `${i === 0 ? 'M' : 'L'}${r2(x + Math.cos(a) * rr)} ${r2(y + Math.sin(a) * rr)}`;
  }
  return `${d}Z`;
}

/** Points scattered inside a disc of radius r, no closer than `gap` to each other. */
function scatter(next: () => number, r: number, count: number, gap: number): [number, number][] {
  const out: [number, number][] = [];
  for (let k = 0; k < count * 6 && out.length < count; k++) {
    const a = next() * Math.PI * 2;
    const d = Math.sqrt(next()) * r;
    const p: [number, number] = [Math.cos(a) * d, Math.sin(a) * d];
    if (out.every(([x, y]) => Math.hypot(x - p[0], y - p[1]) >= gap)) out.push(p);
  }
  return out;
}

/** The marks inside a disc for its technique, drawn by hand for this disc (seeded), clipped to its outline. */
function marks(tech: Technique, r: number, seed: number): string {
  const next = rng(seed);
  switch (tech) {
    case 'frozen-reverse': {
      // hatch: strokes at about 45 degrees, each wobbling, spaced unevenly
      let d = '';
      for (let o = -r * 1.4; o < r * 1.4; o += 6 + next() * 3) {
        d += wobbleLine({ seed: seed + Math.round(o * 10), x1: o - r, y1: r, x2: o + r, y2: -r, amp: 1.2 });
      }
      return d;
    }
    case 'fluid-gel':
      return scatter(next, r - 1.5, Math.max(3, Math.round((r * r) / 18)), 4.5)
        .map(([x, y]) => speck(next, x, y, 1.6 + next() * 0.6))
        .join('');
    case 'aerogel':
      return scatter(next, r - 1, Math.max(4, Math.round((r * r) / 6)), 2.2)
        .map(([x, y]) => speck(next, x, y, 0.55 + next() * 0.4))
        .join('');
    default:
      return '';
  }
}

/** Bubbles for the air: small lumpy rings, each its own size, kept inside the disc. */
function bubbles(r: number, seed: number): { d: string; key: number }[] {
  const next = rng(seed);
  const pts = scatter(next, r * 0.82, Math.max(3, Math.round((r * r) / 40)), 7);
  return pts.map(([x, y], i) => ({
    key: i,
    d: blobPath({ seed: seed + i * 31, cx: x, cy: y, r: 1.6 + next() * Math.min(5, r * 0.18), points: 96, roughness: 0.24, spikes: 0.04, aspect: 0.8 + next() * 0.4 }),
  }));
}

/** A sphere's outline: a blob round its true radius, wandering a few per cent. */
export const discPath = (r: number, seed: number, t = 0) =>
  blobPath({ seed, cx: 0, cy: 0, r, points: 96, roughness: 0.085, spikes: 0.018, aspect: 0.94 + (seed % 7) * 0.02, t });

/** What a disc of a technique is filled with (and what skin or inner skin sits on it). */
function Body({
  tech,
  r,
  seed,
  uid,
  signature,
  skinRef,
}: {
  tech: Technique;
  r: number;
  seed: number;
  uid: string;
  signature?: boolean;
  skinRef?: (el: SVGPathElement | null) => void;
}) {
  const outline = discPath(r, seed);
  const ink = signature ? 'var(--m-ink)' : TECH_INK[tech];
  const clipId = `${uid}-c${seed}`;
  const field = signature ? 'var(--m-tang)' : 'var(--m-plate-in)';
  let inner: ReactNode;
  if (tech === 'direct') inner = <path d={outline} fill={signature ? 'var(--m-tang)' : ink} />;
  else if (tech === 'reverse')
    inner = (
      <>
        <path d={outline} fill={field} />
        <path d={discPath(Math.max(0.5, r - 5), seed + 7)} fill="none" stroke={ink} strokeWidth="1.1" />
      </>
    );
  else if (tech === 'espuma')
    inner = (
      <>
        <path d={outline} fill={field} />
        {bubbles(r, seed).map((b) => (
          <path key={b.key} d={b.d} fill="none" stroke={ink} strokeWidth="1" />
        ))}
      </>
    );
  else {
    const m = marks(tech, r, seed);
    inner = (
      <>
        <clipPath id={clipId}>
          <path d={outline} />
        </clipPath>
        <path d={outline} fill={field} />
        <path d={m} clipPath={`url(#${clipId})`} fill={tech === 'frozen-reverse' ? 'none' : ink} stroke={tech === 'frozen-reverse' ? ink : 'none'} strokeWidth="1.3" />
      </>
    );
  }
  return (
    <>
      {inner}
      <path ref={skinRef} className="rp-disc-skin" d={outline} fill="none" stroke={ink} strokeWidth="1.8" strokeLinejoin="round" />
    </>
  );
}

/** Every millimetre tick as one path: each tick leans and kinks a little, by its own seed. */
function rulerTicks(): string {
  const next = rng(4711);
  let d = '';
  for (let mm = 0; mm <= RULER_MM; mm++) {
    const x = PAD + mm * PX;
    const len = mm % 10 === 0 ? 14 : mm % 5 === 0 ? 10 : 6;
    const y0 = BASE + 6 + (next() - 0.5) * 1.2;
    const lean = (next() - 0.5) * 1.6;
    const kink = (next() - 0.5) * 1.1;
    d += `M${r2(x + (next() - 0.5) * 0.5)} ${r2(y0)}L${r2(x + kink)} ${r2(y0 + len * 0.45)}L${r2(x + lean)} ${r2(y0 + len)}`;
  }
  return d;
}

const RULER_LINE = (t = 0) => wobbleLine({ seed: 91, x1: PAD - 4, y1: BASE + 6, x2: RULER_END + 4, y2: BASE + 6, amp: 2.2, step: 9, t });
const GROUND_LINE = (t = 0) => wobbleLine({ seed: 57, x1: PAD - 10, y1: BASE, x2: W - PAD + 10, y2: BASE, amp: 1.6, step: 8, t });

function Ruler({ lineRef }: { lineRef: (el: SVGPathElement | null) => void }) {
  const ticks = useMemo(() => rulerTicks(), []);
  const labels: ReactNode[] = [];
  for (let mm = 0; mm <= RULER_MM; mm += 10) {
    labels.push(
      <text key={mm} x={PAD + mm * PX} y={BASE + 36} textAnchor="middle" fontSize="12" transform={`rotate(${((mm * 7) % 9) - 4} ${PAD + mm * PX} ${BASE + 32})`}>
        {mm}
      </text>,
    );
  }
  return (
    <g className="rp-ruler" fill="currentColor">
      <path ref={lineRef} d={RULER_LINE()} stroke="currentColor" strokeWidth="2" fill="none" strokeLinecap="round" />
      <path d={ticks} stroke="currentColor" strokeWidth="1.15" fill="none" strokeLinecap="round" strokeLinejoin="round" />
      {labels}
      <text x={RULER_END} y={BASE + 54} textAnchor="end" fontSize="12">
        mm
      </text>
    </g>
  );
}

/** A sort button's lumpy patch: the shape sits on a decorative child, so the focus ring on the button is never cut. */
const SORT_PATCH = MODES.map((_, i) => jitterPolygonCss({ seed: 300 + i * 17, tear: 7, perSide: 16 }));

export function Plate({ hot, onHot }: { hot: string | null; onHot: (id: string | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const uid = useId().replace(/:/g, '');
  const [mode, setMode] = useState<PlateMode>('order');
  const [vernier, setVernier] = useState(26);
  const placed = useMemo(() => layoutPlate(mode), [mode]);
  const near = nearDiameter(vernier);

  // The boil: the ruler, the ground and each skin redrawn from a moving phase.
  const figRef = useRef<HTMLElement | null>(null);
  const rulerRef = useRef<SVGPathElement | null>(null);
  const groundRef = useRef<SVGPathElement | null>(null);
  const skins = useRef(new Map<string, SVGPathElement>());
  const lastBoil = useRef(-1);
  const tier = useLiveLoop(
    figRef,
    (s) => {
      if (tier !== 'full') return;
      // a hand-drawn boil is drawn on threes: about 12 new drawings a second, whatever the display rate
      const step = Math.floor(s * 12);
      if (step === lastBoil.current) return;
      lastBoil.current = step;
      const ph = step / 12 * 0.35;
      rulerRef.current?.setAttribute('d', RULER_LINE(ph));
      groundRef.current?.setAttribute('d', GROUND_LINE(ph * 1.3));
      for (const c of COURSES) {
        const el = skins.current.get(c.id);
        if (el) el.setAttribute('d', discPath((c.diameterMm * PX) / 2, c.no * 101, ph * 1.7));
      }
    },
    {
      onStill: () => {
        rulerRef.current?.setAttribute('d', RULER_LINE());
        groundRef.current?.setAttribute('d', GROUND_LINE());
        for (const c of COURSES) skins.current.get(c.id)?.setAttribute('d', discPath((c.diameterMm * PX) / 2, c.no * 101));
      },
      fps: 12,
    },
  );

  const labels: Record<PlateMode, string> = {
    order: t('menu.sortOrder', { defaultValue: 'Running order' }),
    diameter: t('menu.sortDiameter', { defaultValue: 'Diameter' }),
    temp: t('menu.sortTemp', { defaultValue: 'Temperature' }),
  };

  const jawX = PAD;
  const readout =
    near.length > 0
      ? t('menu.vernierNear', {
          defaultValue: '{{mm}} mm: {{names}}',
          mm: vernier,
          names: near.map((c) => `${courseText(c.id, t).name} (${c.diameterMm} mm)`).join('; '),
        })
      : t('menu.vernierNone', { defaultValue: '{{mm}} mm: no course within a millimetre.', mm: vernier });

  const jaw = vernier * PX;

  return (
    <figure className="rp-plate" ref={figRef}>
      <figcaption className="rp-plate-head">
        <p className="rp-kicker">{t('menu.plateKicker', { defaultValue: 'Calibration plate · drawn at 1 mm = 3.78 px' })}</p>
        <div className="rp-sort" role="group" aria-label={t('menu.sortLabel', { defaultValue: 'Sort the spheres by' })}>
          {MODES.map((m, i) => (
            <button key={m} type="button" className="rp-sort-btn" aria-pressed={mode === m} onClick={() => setMode(m)}>
              <span aria-hidden="true" className="rp-sort-patch" style={{ clipPath: SORT_PATCH[i] }} />
              <span aria-hidden="true" className="rp-sort-mark">
                {mode === m ? '■' : '□'}
              </span>
              <span className="rp-sort-word">{labels[m]}</span>
            </button>
          ))}
        </div>
      </figcaption>

      <div className="rp-plate-scroll">
        <div className="rp-plate-clip" style={{ ['--clip' as string]: `${CLIP[mode]}px` }}>
          <svg
            className="rp-plate-svg"
            viewBox={`0 0 ${W} ${H}`}
            width={W}
            height={H}
            role="group"
            aria-label={t('menu.plateLabel', { defaultValue: 'The nine courses drawn at their true size' })}
          >
            {mode === 'temp' ? (
              <g className="rp-temp-axis" fill="currentColor" aria-hidden="true">
                {[0, 10, 20, 30, 40, 50, 60, 70].map((c) => {
                  const y = BASE - 8 - c * TEMP_PX;
                  return (
                    <g key={c}>
                      <path d={wobbleLine({ seed: 600 + c, x1: PAD, y1: y, x2: W - PAD - 52, y2: y, amp: 2.5, step: 10 })} stroke="currentColor" strokeWidth="1" fill="none" strokeDasharray="3 6" opacity=".55" />
                      <text x={W - PAD} y={y + 4} textAnchor="end" fontSize="12">
                        {c} °C
                      </text>
                    </g>
                  );
                })}
              </g>
            ) : null}
            <path ref={groundRef} d={GROUND_LINE()} stroke="currentColor" strokeWidth="2" fill="none" strokeLinecap="round" />
            <Ruler lineRef={(el) => (rulerRef.current = el)} />

            {/* the calliper: the vernier's jaws, open at the size the slider says, drawn by hand */}
            <g className="rp-calliper" aria-hidden="true" transform={`translate(${jawX} ${BASE + 70})`}>
              <path
                d={
                  wobbleLine({ seed: 21, x1: 0, y1: 0, x2: 0, y2: 26, amp: 1.2 }) +
                  wobbleLine({ seed: 22, x1: jaw, y1: 0, x2: jaw, y2: 26, amp: 1.2 }) +
                  wobbleLine({ seed: 23, x1: 0, y1: 13, x2: Math.max(jaw, 2), y2: 13, amp: 1.6 })
                }
                stroke="var(--m-plum)"
                strokeWidth="2.2"
                fill="none"
                strokeLinecap="round"
              />
              <text x={jaw + 8} y="18" fontSize="13" fill="var(--m-plum)">
                {vernier} mm
              </text>
            </g>

            {[...placed]
              .sort((a, b) => b.r - a.r)
              .map((p) => {
                const c = COURSES.find((k) => k.id === p.id)!;
                const i = COURSES.indexOf(c);
                const isNear = near.some((n) => n.id === c.id);
                const name = courseText(c.id, t).name;
                return (
                  <RrLink
                    key={c.id}
                    to={`/rebar-rutabaga/menu/${c.id}`}
                    className="rp-disc"
                    aria-label={t('menu.discLabel', {
                      defaultValue: 'Course {{no}}, {{name}}, {{mm}} mm, {{temp}} °C',
                      no: c.no,
                      name,
                      mm: c.diameterMm,
                      temp: c.tempC,
                    })}
                    data-hot={hot === c.id || isNear ? 'true' : 'false'}
                    onMouseEnter={() => onHot(c.id)}
                    onMouseLeave={() => onHot(null)}
                    onFocus={() => onHot(c.id)}
                    onBlur={() => onHot(null)}
                  >
                    <g className="rp-disc-g" style={{ transform: `translate(${p.x}px, ${p.y}px)`, transitionDelay: `${i * 30}ms` }}>
                      <path className="rp-disc-hit" d={discPath(Math.max(p.r + 4, 22), c.no * 13)} fill="transparent" />
                      <path className="rp-disc-ring" d={discPath(p.r + 6, c.no * 17 + 3)} fill="none" stroke="var(--m-magenta)" strokeWidth="2.4" />
                      <g className="rp-disc-body">
                        <Body
                          tech={c.technique}
                          r={p.r}
                          seed={c.no * 101}
                          uid={uid}
                          signature={c.signature}
                          skinRef={(el) => {
                            if (el) skins.current.set(c.id, el);
                            else skins.current.delete(c.id);
                          }}
                        />
                      </g>
                      <text className="rp-disc-no" y={-p.r - 10} textAnchor="middle" fontSize="13" fill="currentColor">
                        {String(c.no).padStart(2, '0')}
                      </text>
                    </g>
                  </RrLink>
                );
              })}
          </svg>
        </div>
      </div>

      <div className="rp-vernier">
        <label htmlFor={`${uid}-v`}>{t('menu.vernier', { defaultValue: 'Vernier, 2 to 38 mm' })}</label>
        <input id={`${uid}-v`} type="range" min={2} max={38} step={1} value={vernier} onChange={(e) => setVernier(Number(e.target.value))} />
        <p className="rp-vernier-out" aria-live="polite">
          {readout}
        </p>
      </div>

      <ul className="rp-legend" aria-label={t('menu.legend', { defaultValue: 'How each sphere is set' })}>
        {TECHNIQUES.map((tech, i) => (
          <li key={tech}>
            <svg width="34" height="34" viewBox="-17 -17 34 34" aria-hidden="true">
              <Body tech={tech} r={13} seed={900 + i * 7} uid={`${uid}l`} />
            </svg>
            <span>{techniqueText(tech, t).name}</span>
          </li>
        ))}
        <li>
          <svg width="34" height="34" viewBox="-17 -17 34 34" aria-hidden="true">
            <Body tech="direct" r={13} seed={977} uid={`${uid}l`} signature />
          </svg>
          <span>{t('menu.signature', { defaultValue: 'The one on the sign' })}</span>
        </li>
      </ul>
    </figure>
  );
}
