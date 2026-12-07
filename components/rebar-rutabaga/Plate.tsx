/**
 * The calibration plate: the nine spheres at the size they arrive (1 mm = 3.78 CSS px, the 96 dpi reference pixel),
 * standing on a millimetre ruler, which you can re-sort by running order, by diameter or by serving temperature.
 *
 * The technique of each sphere is drawn as a fill (solid, ring, hatch, dots, bubbles, stipple), not as a colour;
 * the one on the sign is the only vermilion. A vernier (a native range input) opens a calliper at true size and names
 * the courses within a millimetre of it. Every disc is a link to its course. A table row and its disc ring together.
 *
 * Motion is CSS transform transitions (500 ms, 30 ms stagger) and none at all under reduced motion.
 */
import { useId, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import type { Course, Technique } from '@/lib/rebar-rutabaga/menu';
import { courseText, techniqueText } from './copy';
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

/** The six fills, one per technique, drawn once per plate. */
function Fills({ uid }: { uid: string }) {
  const stipple = useMemo(() => {
    let s = 7;
    const rnd = () => ((s = (s * 16807) % 2147483647) - 1) / 2147483646;
    return Array.from({ length: 26 }, () => [rnd() * 12, rnd() * 12] as const);
  }, []);
  return (
    <defs>
      <pattern id={`${uid}-hatch`} width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
        <path d="M0 0V7" stroke="currentColor" strokeWidth="1.4" />
      </pattern>
      <pattern id={`${uid}-dots`} width="9" height="9" patternUnits="userSpaceOnUse">
        <circle cx="4.5" cy="4.5" r="1.7" fill="currentColor" />
      </pattern>
      <pattern id={`${uid}-bubbles`} width="22" height="22" patternUnits="userSpaceOnUse">
        <circle cx="6" cy="6" r="4.5" fill="none" stroke="currentColor" strokeWidth="1" />
        <circle cx="16" cy="9" r="2.5" fill="none" stroke="currentColor" strokeWidth="1" />
        <circle cx="10" cy="17" r="3.4" fill="none" stroke="currentColor" strokeWidth="1" />
        <circle cx="19.5" cy="19" r="1.4" fill="none" stroke="currentColor" strokeWidth="1" />
      </pattern>
      <pattern id={`${uid}-stipple`} width="12" height="12" patternUnits="userSpaceOnUse">
        {stipple.map(([x, y], i) => (
          <circle key={i} cx={x} cy={y} r="0.7" fill="currentColor" />
        ))}
      </pattern>
    </defs>
  );
}

/** What a disc of a technique is filled with (and what ring or skin sits on it). */
function Body({ tech, r, uid, signature }: { tech: Technique; r: number; uid: string; signature?: boolean }) {
  const skin = <circle r={r} fill="none" stroke="currentColor" strokeWidth="1.6" />;
  const fill = signature ? 'var(--p-fill)' : undefined;
  switch (tech) {
    case 'direct':
      return (
        <>
          <circle r={r} fill={fill ?? 'currentColor'} />
          {skin}
        </>
      );
    case 'reverse':
      return (
        <>
          <circle r={r} fill={fill ?? 'none'} />
          {skin}
          <circle r={Math.max(0, r - 5)} fill="none" stroke={signature ? 'var(--p-bg)' : 'currentColor'} strokeWidth="1" />
        </>
      );
    case 'frozen-reverse':
      return (
        <>
          <circle r={r} fill={`url(#${uid}-hatch)`} />
          {skin}
        </>
      );
    case 'fluid-gel':
      return (
        <>
          <circle r={r} fill={`url(#${uid}-dots)`} />
          {skin}
        </>
      );
    case 'espuma':
      return (
        <>
          <circle r={r} fill={`url(#${uid}-bubbles)`} />
          {skin}
        </>
      );
    default:
      return (
        <>
          <circle r={r} fill={`url(#${uid}-stipple)`} />
          {skin}
        </>
      );
  }
}

function Ruler() {
  const ticks: React.ReactNode[] = [];
  for (let mm = 0; mm <= RULER_MM; mm++) {
    const x = PAD + mm * PX;
    const len = mm % 10 === 0 ? 14 : mm % 5 === 0 ? 10 : 6;
    ticks.push(<path key={mm} d={`M${x} ${BASE + 6}v${len}`} stroke="currentColor" strokeWidth={mm % 10 === 0 ? 1.4 : 1} />);
    if (mm % 10 === 0)
      ticks.push(
        <text key={`t${mm}`} x={x} y={BASE + 36} textAnchor="middle" fontSize="11">
          {mm}
        </text>,
      );
  }
  return (
    <g className="rp-ruler" fill="currentColor">
      <path d={`M${PAD} ${BASE + 6}H${PAD + RULER_MM * PX}`} stroke="currentColor" strokeWidth="1.4" />
      {ticks}
      <text x={PAD + RULER_MM * PX} y={BASE + 52} textAnchor="end" fontSize="11">
        mm
      </text>
    </g>
  );
}

export function Plate({ hot, onHot }: { hot: string | null; onHot: (id: string | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const uid = useId().replace(/:/g, '');
  const [mode, setMode] = useState<PlateMode>('order');
  const [vernier, setVernier] = useState(26);
  const placed = useMemo(() => layoutPlate(mode), [mode]);
  const near = nearDiameter(vernier);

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

  return (
    <figure className="rp-plate">
      <figcaption className="rp-plate-head">
        <p className="rp-kicker">{t('menu.plateKicker', { defaultValue: 'Calibration plate · drawn at 1 mm = 3.78 px' })}</p>
        <div className="rp-sort" role="group" aria-label={t('menu.sortLabel', { defaultValue: 'Sort the spheres by' })}>
          {MODES.map((m) => (
            <button key={m} type="button" className="rp-sort-btn" aria-pressed={mode === m} onClick={() => setMode(m)}>
              <span aria-hidden="true" className="rp-sort-mark">
                {mode === m ? '■' : '□'}
              </span>
              {labels[m]}
            </button>
          ))}
        </div>
      </figcaption>

      <div className="rp-plate-scroll">
        <div className="rp-plate-clip" style={{ ['--clip' as string]: `${CLIP[mode]}px` }}>
        <svg className="rp-plate-svg" viewBox={`0 0 ${W} ${H}`} width={W} height={H} role="group" aria-label={t('menu.plateLabel', { defaultValue: 'The nine courses drawn at their true size' })}>
          <Fills uid={uid} />
          {mode === 'temp' ? (
            <g className="rp-temp-axis" fill="currentColor" aria-hidden="true">
              {[0, 10, 20, 30, 40, 50, 60, 70].map((c) => {
                const y = BASE - 8 - c * TEMP_PX;
                return (
                  <g key={c}>
                    <path d={`M${PAD} ${y}H${W - PAD}`} stroke="currentColor" strokeWidth="1" strokeDasharray="2 5" opacity=".35" />
                    <text x={W - PAD} y={y - 4} textAnchor="end" fontSize="11">
                      {c} °C
                    </text>
                  </g>
                );
              })}
            </g>
          ) : null}
          <path d={`M${PAD} ${BASE}H${W - PAD}`} stroke="currentColor" strokeWidth="1.4" />
          <Ruler />

          {/* the calliper: the vernier's jaws, open at the size the slider says */}
          <g className="rp-calliper" aria-hidden="true" transform={`translate(${jawX} ${BASE + 70})`}>
            <path d={`M0 0v26M${vernier * PX} 0v26M0 13H${vernier * PX}`} stroke="var(--p-accent)" strokeWidth="1.6" fill="none" />
            <text x={vernier * PX + 8} y="17" fontSize="12" fill="var(--p-accent)">
              {vernier} mm
            </text>
          </g>

          {[...placed].sort((a, b) => b.r - a.r).map((p) => {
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
                  <circle className="rp-disc-hit" r={Math.max(p.r + 4, 22)} fill="transparent" />
                  <circle className="rp-disc-ring" r={p.r + 5} fill="none" stroke="var(--p-accent)" strokeWidth="1.6" />
                  <g className="rp-disc-body" color="var(--p-ink)">
                    <Body tech={c.technique} r={p.r} uid={uid} signature={c.signature} />
                  </g>
                  <text className="rp-disc-no" y={-p.r - 10} textAnchor="middle" fontSize="12" fill="currentColor">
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
        {TECHNIQUES.map((tech) => (
          <li key={tech}>
            <svg width="30" height="30" viewBox="-15 -15 30 30" aria-hidden="true" color="var(--p-ink)">
              <Body tech={tech} r={12} uid={uid} />
            </svg>
            <span>{techniqueText(tech, t).name}</span>
          </li>
        ))}
        <li>
          <svg width="30" height="30" viewBox="-15 -15 30 30" aria-hidden="true" color="var(--p-ink)">
            <circle r="12" fill="var(--p-fill)" stroke="var(--p-ink)" strokeWidth="1.6" />
          </svg>
          <span>{t('menu.signature', { defaultValue: 'The one on the sign' })}</span>
        </li>
      </ul>
    </figure>
  );
}
