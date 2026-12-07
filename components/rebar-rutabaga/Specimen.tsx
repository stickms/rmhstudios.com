/**
 * One sphere at its own scale on a plain stage, built from a seeded PRNG so it is the same on every visit
 * (`lib/rebar-rutabaga/specimen.ts`), with a mercury thermometer on the −20 to 70 °C axis and a scale bar. The bite
 * ruptures the skin: a gap opens in the skin, the sphere settles and its liquid spreads as a puddle (600 ms), and
 * under reduced motion the frames just swap. Plain SVG, at most about 900 nodes, no canvas.
 */
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { Technique } from '@/lib/rebar-rutabaga/menu';
import { TEMP_AXIS_C } from '@/lib/rebar-rutabaga/menu';
import { mercuryLevel, scaleBarMm, specimenShape } from '@/lib/rebar-rutabaga/specimen';

const VB_W = 400;
const VB_H = 520;
const CX = 226;
const CY = 244;
/** The sphere fills 62 % of the stage's width. */
const R = (VB_W * 0.62) / 2;
const TUBE = { x: 46, top: 74, bottom: 430 };

interface Props {
  id: string;
  technique: Technique;
  diameterMm: number;
  tempC: number;
  bitten: boolean;
}

export function Specimen({ id, technique, diameterMm, tempC, bitten }: Props) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const shape = useMemo(() => specimenShape(id, technique), [id, technique]);
  const caviar = technique === 'direct';
  const pxPerMm = caviar ? 4 : (R * 2) / diameterMm;
  const barMm = scaleBarMm(pxPerMm);
  const barPx = barMm * pxPerMm;
  const frozen = technique === 'frozen-reverse';
  const level = mercuryLevel(tempC);
  const tubeH = TUBE.bottom - TUBE.top;
  const mercuryTop = TUBE.bottom - level * tubeH;
  const gid = `sp-${id}`;

  return (
    <svg className="rp-specimen" viewBox={`0 0 ${VB_W} ${VB_H}`} role="img" data-bitten={bitten ? 'true' : 'false'} aria-label={t('course.stageLabel', { defaultValue: 'The sphere drawn to scale, with a thermometer and a scale bar' })}>
      <defs>
        <radialGradient id={`${gid}-core`} cx="38%" cy="32%" r="80%">
          <stop offset="0" style={{ stopColor: 'color-mix(in oklab, var(--p-accent) 55%, white)' }} />
          <stop offset="0.5" style={{ stopColor: 'var(--p-accent)' }} />
          <stop offset="1" style={{ stopColor: 'color-mix(in oklab, var(--p-accent) 55%, var(--p-bg))' }} />
        </radialGradient>
        <pattern id={`${gid}-frost`} width="46" height="46" patternUnits="userSpaceOnUse">
          <path d="M23 6V40M8 14.5L38 31.5M38 14.5L8 31.5" stroke="var(--p-accent)" strokeWidth="0.8" fill="none" />
        </pattern>
      </defs>

      {frozen ? <rect className="rp-frost" x="0" y="0" width={VB_W} height={VB_H} fill={`url(#${gid}-frost)`} /> : null}

      {/* thermometer */}
      <g className="rp-thermo" aria-hidden="true">
        <rect x={TUBE.x - 7} y={TUBE.top} width="14" height={tubeH} rx="7" fill="none" stroke="var(--p-ink)" strokeWidth="1.5" />
        <circle cx={TUBE.x} cy={TUBE.bottom + 14} r="16" fill="var(--p-accent)" stroke="var(--p-ink)" strokeWidth="1.5" />
        <rect className="rp-mercury" x={TUBE.x - 3} y={mercuryTop} width="6" height={TUBE.bottom - mercuryTop + 4} fill="var(--p-accent)" />
        {[-20, -10, 0, 10, 20, 30, 40, 50, 60, 70].map((c) => {
          const y = TUBE.bottom - mercuryLevel(c) * tubeH;
          const major = c % 20 === 0 || c === -10 ? c % 20 === 0 : false;
          return (
            <g key={c}>
              <path d={`M${TUBE.x + 12} ${y}h${major ? 12 : 7}`} stroke="var(--p-ink)" strokeWidth="1" />
              {major ? (
                <text x={TUBE.x + 28} y={y + 4} fontSize="11" fill="var(--p-muted)" fontFamily="var(--p-mono)">
                  {c}
                </text>
              ) : null}
            </g>
          );
        })}
        <path d={`M${TUBE.x - 20} ${mercuryTop}h${40}`} stroke="var(--p-accent)" strokeWidth="1.5" strokeDasharray="3 3" />
        <text x={TUBE.x} y={TUBE.top - 14} textAnchor="middle" fontSize="12" fill="var(--p-ink)" fontFamily="var(--p-mono)">
          {tempC} °C
        </text>
      </g>

      {/* the sphere */}
      <g className="rp-sp" transform={`translate(${CX} ${CY})`}>
        <ellipse className="rp-puddle" cx="0" cy={caviar ? 150 : R + 22} rx={R * 0.95} ry="15" fill="var(--p-accent)" opacity="0.85" />
        <g className="rp-sp-body">
          {caviar ? (
            <g>
              <path d="M-130 62C-104 100 104 100 130 62L0 62Z" fill="var(--p-muted)" opacity="0.5" />
              <path d="M118 66H206" stroke="var(--p-muted)" strokeWidth="6" strokeLinecap="round" opacity="0.5" />
              <path d="M-130 62H130" stroke="var(--p-ink)" strokeWidth="1.5" />
              <g transform="translate(0 60) scale(1.6)">
                {shape.discs.map(([x, y, r], i) => (
                  <circle key={i} cx={x} cy={y} r={r} fill={`url(#${gid}-core)`} stroke="var(--p-bg)" strokeWidth="0.3" />
                ))}
              </g>
            </g>
          ) : (
            <>
              {technique === 'espuma' ? null : technique === 'fluid-gel' ? null : technique === 'aerogel' ? null : (
                <circle r={R - 4} fill={`url(#${gid}-core)`} opacity={frozen ? 0.55 : 1} />
              )}
              {shape.discs.map(([x, y, r], i) =>
                technique === 'espuma' ? (
                  <circle key={i} cx={x * R} cy={y * R} r={r * R} fill="var(--p-ink)" fillOpacity="0.1" stroke="var(--p-accent)" strokeWidth="1.2" />
                ) : (
                  <circle key={i} cx={x * R} cy={y * R} r={r * R} fill={`url(#${gid}-core)`} stroke="var(--p-bg)" strokeWidth="1" />
                ),
              )}
              {shape.dots.map(([x, y, r], i) => (
                <circle key={i} cx={x * R} cy={y * R} r={Math.max(0.9, r * R)} fill="var(--p-ink)" fillOpacity="0.82" />
              ))}
              {shape.needles.map(([x1, y1, x2, y2], i) => (
                <path key={i} d={`M${x1 * R} ${y1 * R}L${x2 * R} ${y2 * R}`} stroke="var(--p-ink)" strokeWidth="1.4" strokeLinecap="round" opacity="0.8" />
              ))}
              {technique === 'direct' || technique === 'espuma' ? null : (
                <circle
                  className="rp-skin"
                  r={R}
                  fill="none"
                  stroke="var(--p-ink)"
                  strokeWidth={technique === 'reverse' ? 5 : 3}
                  pathLength={100}
                  strokeDasharray={bitten ? '86 14' : '100 0'}
                  transform="rotate(-62)"
                />
              )}
              {technique === 'reverse' ? <circle r={R - 12} fill="none" stroke="var(--p-bg)" strokeWidth="1" opacity="0.5" /> : null}
              {technique === 'espuma' ? <circle r={R} fill="none" stroke="var(--p-muted)" strokeWidth="1" strokeDasharray="2 6" /> : null}
              <path d={`M${-R * 0.55} ${-R * 0.62}A${R * 0.84} ${R * 0.84} 0 0 1 ${-R * 0.1} ${-R * 0.84}`} fill="none" stroke="#fff" strokeOpacity="0.5" strokeWidth="5" strokeLinecap="round" />
            </>
          )}
        </g>
      </g>

      {/* scale bar */}
      <g className="rp-scalebar" transform={`translate(${CX - barPx / 2} ${VB_H - 34})`}>
        <path d={`M0 0v10M${barPx} 0v10M0 5H${barPx}`} stroke="var(--p-ink)" strokeWidth="1.5" fill="none" />
        <text x={barPx / 2} y="26" textAnchor="middle" fontSize="12" fill="var(--p-ink)" fontFamily="var(--p-mono)">
          {barMm} mm
        </text>
      </g>
    </svg>
  );
}
