/**
 * One sphere at its own scale on its stage, built from a seeded PRNG so it is the same on every visit
 * (`lib/rebar-rutabaga/specimen.ts`), with a mercury thermometer on the −20 to 70 °C axis and a scale bar.
 *
 * The maximalist redesign (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Course"): nothing
 * here is a circle or a ruled line. The sphere's outline is a lumpy polygon (`lobedPath`) whose radius wanders by
 * several per cent in four octaves round the true one (its mean is exactly the true radius, so the scale holds), and
 * it breathes: in the full motion tier the outline is redrawn 15 times a second through `useLiveLoop` (two path
 * strings of 160 points, well under a millisecond); in the lite tier a CSS scale
 * pulse stands in; under Still it is the still blob. Pearls, bubbles and stipple are lumps (irregular polygons), many
 * to one path. The bite ruptures the skin: a gap opens in the outline, the sphere settles and its liquid spreads as a
 * puddle (600 ms); under Still the frames just swap.
 */
import { useCallback, useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { Technique } from '@/lib/rebar-rutabaga/menu';
import { blobPath, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { hashId, lobedPath, lumpPath, lumpsPath, mercuryLevel, mulberry32, scaleBarMm, specimenShape, tubePath } from '@/lib/rebar-rutabaga/specimen';
import { useLiveLoop } from './motion/useLiveLoop';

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
  /** A paper scan worked into the sphere's middle (second pass: no stretch of the stage is one flat colour). */
  grain?: string;
}

/** A thin crescent of highlight, upper left, as a closed polygon of straight steps. */
function highlight(r: number, seed: number): string {
  const pts: string[] = [];
  const n = 22;
  const rnd = mulberry32(seed ^ 0x3c1);
  const wob = (i: number) => 0.018 * Math.sin(i * 0.9 + seed) + (rnd() - 0.5) * 0.006;
  for (let i = 0; i <= n; i++) {
    const a = (-150 + (i / n) * 52) * (Math.PI / 180);
    const w = 0.84 + wob(i);
    pts.push(`${(Math.cos(a) * r * w).toFixed(2)} ${(Math.sin(a) * r * w).toFixed(2)}`);
  }
  for (let i = n; i >= 0; i--) {
    const a = (-146 + (i / n) * 44) * (Math.PI / 180);
    const w = 0.76 + 0.05 * Math.sin((i / n) * Math.PI) + wob(i + 40);
    pts.push(`${(Math.cos(a) * r * w).toFixed(2)} ${(Math.sin(a) * r * w).toFixed(2)}`);
  }
  return `M${pts.join('L')}Z`;
}

export function Specimen({ id, technique, diameterMm, tempC, bitten, grain }: Props) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const seed = useMemo(() => hashId(id), [id]);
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

  const skinAt = useCallback((tt: number) => lobedPath(seed, 0, 0, R, tt, 160), [seed]);
  const coreAt = useCallback((tt: number) => lobedPath(seed ^ 0x5bd1, 0, 0, R - 4, tt, 140, 1.1), [seed]);
  const still = useMemo(() => ({ skin: skinAt(0), core: coreAt(0) }), [skinAt, coreAt]);

  /** The decorative pieces, all straight steps and lumps, made once per course. */
  const art = useMemo(() => {
    const rng = mulberry32(seed ^ 0x2f1);
    const discs = shape.discs;
    const frost = frozen
      ? Array.from({ length: 16 }, (_, i) => {
          const x = 20 + rng() * (VB_W - 40);
          const y = 20 + rng() * (VB_H - 60);
          const s = 7 + rng() * 14;
          return [0, 1, 2].map((k) => {
            const a = ((k * 60 + rng() * 12) * Math.PI) / 180;
            return wobbleLine({ seed: seed + i * 31 + k, x1: x - Math.cos(a) * s, y1: y - Math.sin(a) * s, x2: x + Math.cos(a) * s, y2: y + Math.sin(a) * s, amp: 1.2 });
          }).join('');
        }).join('')
      : '';
    return {
      heap: caviar ? lumpsPath(discs, 1, seed) : '',
      discs: !caviar && discs.length ? lumpsPath(discs, R, seed) : '',
      dots: shape.dots.length ? lumpsPath(shape.dots, R, seed + 3, 0.9) : '',
      needles: shape.needles.map(([x1, y1, x2, y2], i) => wobbleLine({ seed: seed + 400 + i, x1: x1 * R, y1: y1 * R, x2: x2 * R, y2: y2 * R, amp: 1.5 })).join(''),
      frost,
      puddle: blobPath({ seed: seed + 9, cx: 0, cy: caviar ? 150 : R + 22, r: 17, points: 110, roughness: 0.3, spikes: 0.06, aspect: (R * 0.95) / 17 }),
      spoonBowl: blobPath({ seed: seed + 11, cx: 0, cy: 72, r: 26, points: 110, roughness: 0.22, spikes: 0.05, aspect: 5 }),
      spoonHandle: wobbleLine({ seed: seed + 12, x1: 118, y1: 64, x2: 206, y2: 68, amp: 6 }),
      spoonRim: wobbleLine({ seed: seed + 13, x1: -130, y1: 62, x2: 130, y2: 62, amp: 7 }),
      inner: lobedPath(seed + 14, 0, 0, R - 14, 0, 140, 1.4),
      tube: tubePath(seed + 15, 14, tubeH),
      bulb: lobedPath(seed + 16, TUBE.x, TUBE.bottom + 15, 16, 0, 72, 3.6, 1.12),
      mercury: tubePath(seed + 17, 6, TUBE.bottom - mercuryTop + 4),
      level: wobbleLine({ seed: seed + 18, x1: TUBE.x - 20, y1: mercuryTop, x2: TUBE.x + 20, y2: mercuryTop, amp: 1.5 }),
      bar: [wobbleLine({ seed: seed + 19, x1: 0, y1: 5, x2: barPx, y2: 5, amp: 1.2 }), wobbleLine({ seed: seed + 20, x1: 0, y1: 0, x2: 0, y2: 10, amp: 0.8 }), wobbleLine({ seed: seed + 21, x1: barPx, y1: 0, x2: barPx, y2: 10, amp: 0.8 })].join(''),
      shine: highlight(R, seed),
      caviarShine: lumpPath(-40, 20, 6, seed + 22, 9, 0.3),
      // flat chips under the labels, so the words never sit on a picture of the swarm
      tempChip: blobPath({ seed: seed + 23, cx: TUBE.x, cy: TUBE.top - 18, r: 14, points: 96, roughness: 0.1, spikes: 0.02, aspect: 2.1 }),
      barChip: blobPath({ seed: seed + 24, cx: barPx / 2, cy: 12, r: 16, points: 96, roughness: 0.1, spikes: 0.02, aspect: Math.max(2.2, barPx / 26) }),
    };
  }, [seed, shape, frozen, caviar, tubeH, mercuryTop, barPx]);

  const ticks = useMemo(
    () =>
      [-20, -10, 0, 10, 20, 30, 40, 50, 60, 70].map((c) => {
        const y = TUBE.bottom - mercuryLevel(c) * tubeH;
        const major = c % 20 === 0;
        return { c, y, major, d: wobbleLine({ seed: seed + 600 + c, x1: TUBE.x + 12, y1: y, x2: TUBE.x + 12 + (major ? 12 : 7), y2: y, amp: 0.9 }) };
      }),
    [seed, tubeH],
  );

  const svgRef = useRef<SVGSVGElement>(null);
  const skinRef = useRef<SVGPathElement>(null);
  const coreRef = useRef<SVGPathElement>(null);
  const lastDraw = useRef(-1);
  const breathe = !caviar && technique !== 'espuma';
  const tier = useLiveLoop(
    svgRef,
    (s) => {
      if (!breathe) return;
      // The breath is slow, so the outline is redrawn 15 times a second, not every frame: each redraw repaints the
      // whole specimen (its stipple and gradients), and at 15 a second that costs a quarter of what 60 would.
      if (s - lastDraw.current < 0.75 / 15 && s >= lastDraw.current) return;
      lastDraw.current = s;
      // one breath every ~5.5 s; the noise phase drifts slowly so the outline boils as it breathes
      const tt = s * 0.55;
      const swell = 1 + 0.018 * Math.sin(s * 1.14);
      skinRef.current?.setAttribute('d', skinAt(tt));
      coreRef.current?.setAttribute('d', coreAt(tt + 0.4));
      skinRef.current?.parentElement?.setAttribute('transform', `scale(${swell.toFixed(4)})`);
    },
    {
      onStill: () => {
        skinRef.current?.setAttribute('d', still.skin);
        coreRef.current?.setAttribute('d', still.core);
        skinRef.current?.parentElement?.removeAttribute('transform');
      },
      fps: 15,
    },
  );

  return (
    <svg
      ref={svgRef}
      className="rp-specimen"
      viewBox={`0 0 ${VB_W} ${VB_H}`}
      role="img"
      data-bitten={bitten ? 'true' : 'false'}
      data-tier={tier}
      aria-label={t('course.stageLabel', { defaultValue: 'The sphere drawn to scale, with a thermometer and a scale bar' })}
    >
      <defs>
        <radialGradient id={`${gid}-core`} cx="38%" cy="32%" r="80%">
          <stop offset="0" style={{ stopColor: 'color-mix(in oklab, var(--p-accent) 50%, white)' }} />
          <stop offset="0.5" style={{ stopColor: 'var(--p-accent)' }} />
          <stop offset="1" style={{ stopColor: 'color-mix(in oklab, var(--p-accent) 50%, var(--c-hot2))' }} />
        </radialGradient>
        <clipPath id={`${gid}-grain`}>
          <path d={art.inner} />
        </clipPath>
      </defs>

      {frozen ? <path className="rp-frost" d={art.frost} fill="none" stroke="var(--p-accent)" strokeWidth="1" /> : null}

      {/* thermometer */}
      <g className="rp-thermo" aria-hidden="true">
        <path d={art.tube} transform={`translate(${TUBE.x} ${TUBE.top})`} fill="none" stroke="var(--p-ink)" strokeWidth="1.5" />
        <path d={art.bulb} fill="var(--c-hot1)" stroke="var(--p-ink)" strokeWidth="1.5" />
        <path className="rp-mercury" d={art.mercury} transform={`translate(${TUBE.x} ${mercuryTop})`} fill="var(--c-hot1)" />
        {ticks.map(({ c, y, major, d }) => (
          <g key={c}>
            <path d={d} stroke="var(--p-ink)" strokeWidth="1" fill="none" />
            {major ? <path d={lumpPath(TUBE.x + 37, y, 13, seed + 700 + c, 9, 0.18)} fill="var(--p-bg)" /> : null}
            {major ? (
              <text x={TUBE.x + 28} y={y + 4} fontSize="11" fill="var(--p-muted)" fontFamily="var(--p-mono)">
                {c}
              </text>
            ) : null}
          </g>
        ))}
        <path d={art.level} stroke="var(--c-hot1)" strokeWidth="1.5" strokeDasharray="3 3" fill="none" />
        <path d={art.tempChip} fill="var(--p-bg)" />
        <text x={TUBE.x} y={TUBE.top - 14} textAnchor="middle" fontSize="12" fill="var(--p-ink)" fontFamily="var(--p-mono)">
          {tempC} °C
        </text>
      </g>

      {/* the sphere */}
      <g className="rp-sp" transform={`translate(${CX} ${CY})`}>
        <path className="rp-puddle" d={art.puddle} fill="var(--p-accent)" />
        <g className="rp-sp-body">
          {caviar ? (
            <g>
              <path d={art.spoonBowl} fill="var(--p-muted)" opacity="0.5" />
              <path d={art.spoonHandle} stroke="var(--p-muted)" strokeWidth="6" strokeLinecap="round" fill="none" opacity="0.5" />
              <path d={art.spoonRim} stroke="var(--p-ink)" strokeWidth="1.5" fill="none" />
              <g transform="translate(0 60) scale(1.6)">
                <path className="rp-heap" d={art.heap} fill={`url(#${gid}-core)`} stroke="var(--p-bg)" strokeWidth="0.3" />
                <path d={art.caviarShine} fill="#fff" opacity="0.5" />
              </g>
            </g>
          ) : (
            <g className="rp-breath">
              {technique === 'espuma' || technique === 'fluid-gel' || technique === 'aerogel' ? null : (
                <path ref={coreRef} className="rp-core" d={still.core} fill={`url(#${gid}-core)`} opacity={frozen ? 0.55 : 1} />
              )}
              {grain && technique !== 'espuma' ? (
                <image
                  className="rp-grain"
                  href={grain}
                  x={-R}
                  y={-R}
                  width={R * 2}
                  height={R * 2}
                  preserveAspectRatio="xMidYMid slice"
                  clipPath={`url(#${gid}-grain)`}
                  opacity="0.5"
                  style={{ mixBlendMode: 'multiply' }}
                  aria-hidden="true"
                />
              ) : null}
              {art.discs ? (
                technique === 'espuma' ? (
                  <path d={art.discs} fill="var(--p-ink)" fillOpacity="0.1" stroke="var(--p-accent)" strokeWidth="1.2" />
                ) : (
                  <path d={art.discs} fill={`url(#${gid}-core)`} stroke="var(--p-bg)" strokeWidth="1" />
                )
              ) : null}
              {art.dots ? <path d={art.dots} fill="var(--p-ink)" fillOpacity="0.82" /> : null}
              {art.needles ? <path d={art.needles} stroke="var(--p-ink)" strokeWidth="1.4" strokeLinecap="round" fill="none" opacity="0.8" /> : null}
              {technique === 'espuma' ? (
                <path d={still.skin} fill="none" stroke="var(--p-muted)" strokeWidth="1" strokeDasharray="2 6" />
              ) : (
                <path
                  ref={skinRef}
                  className="rp-skin"
                  d={still.skin}
                  fill="none"
                  stroke="var(--p-ink)"
                  strokeWidth={technique === 'reverse' ? 5 : 3}
                  pathLength={100}
                  strokeDasharray={bitten ? '86 14' : '100 0'}
                  transform="rotate(-62)"
                />
              )}
              {technique === 'reverse' ? <path d={art.inner} fill="none" stroke="var(--p-bg)" strokeWidth="1" opacity="0.5" /> : null}
              <path d={art.shine} fill="#fff" fillOpacity="0.5" />
            </g>
          )}
        </g>
      </g>

      {/* scale bar */}
      <g className="rp-scalebar" transform={`translate(${CX - barPx / 2} ${VB_H - 34})`}>
        <path d={art.barChip} fill="var(--p-bg)" />
        <path d={art.bar} stroke="var(--p-ink)" strokeWidth="1.5" fill="none" />
        <text x={barPx / 2} y="26" textAnchor="middle" fontSize="12" fill="var(--p-ink)" fontFamily="var(--p-mono)">
          {barMm} mm
        </text>
      </g>
    </svg>
  );
}
