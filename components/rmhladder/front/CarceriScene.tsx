/**
 * The Carceri plate: an engraving of receding voussoired portals, a central flight climbing between them, a flying
 * stair, a gallery and hanging chains, lit from the far end (chiaroscuro: the nearest portal is the darkest, the
 * vanishing point the brightest). Decorative (`aria-hidden`); the hero carries the same six rungs as a real list.
 *
 * Its three depth layers are groups the hero scrubs at different rates to climb into the vault. Every line is a
 * `pathLength="1"` stroke classed `.lx-draw`, so the plate can be engraved in on arrival.
 */
import { useId, useMemo } from 'react';
import {
  PORTAL_DEPTHS,
  VIEW_H,
  VIEW_W,
  chain,
  flyingStair,
  gallery,
  orthogonals,
  portal,
  stair,
  vaultBand,
} from './carceri-geometry';
import { HatchDefs, roman } from '../site/ornament';

const D = { pathLength: 1, className: 'lx-draw' } as const;

/** Which treads carry the six rung numerals (every other tread from the second). */
export const RUNG_TREADS = [1, 3, 5, 7, 9, 11] as const;

export function CarceriScene({ activeRung = -1, className = '' }: { activeRung?: number; className?: string }) {
  const prefix = useId().replace(/:/g, '');
  const g = useMemo(() => {
    const portals = PORTAL_DEPTHS.map((z) => portal(z));
    const bands = PORTAL_DEPTHS.slice(0, -1).map((z, i) => vaultBand(z, PORTAL_DEPTHS[i + 1]!));
    return {
      portals,
      bands,
      ortho: orthogonals(),
      stair: stair(),
      gallery: gallery(),
      flyL: flyingStair([150, 780], 11, 30, -27),
      flyR: flyingStair([1160, 520], 8, 26, -22, 30),
      chains: [chain(470, 0, 24), chain(1130, 0, 20), chain(640, 110, 12, 14), chain(960, 130, 10, 14)],
    };
  }, []);
  const hatch = `url(#${prefix}-h)`;
  const cross = `url(#${prefix}-x)`;

  return (
    <svg
      className={`lx-scene ${className}`}
      viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
      preserveAspectRatio="xMidYMid slice"
      aria-hidden
      focusable="false"
    >
      <HatchDefs prefix={prefix} />
      <rect width={VIEW_W} height={VIEW_H} fill={`url(#${prefix}-light)`} />

      <g className="lx-scene__far">
        {g.portals.slice(3).map((p, i) => (
          <g key={i}>
            <path d={p.piers} fill={hatch} className="lx-scene__shade" />
            <path {...D} d={p.frame} />
            <path {...D} d={p.voussoirs} />
          </g>
        ))}
        {g.bands.slice(3).map((d, i) => (
          <path key={i} d={d} fill={i % 2 ? cross : hatch} className="lx-scene__shade lx-scene__shade--soft" />
        ))}
        <path {...D} d={g.ortho} />
      </g>

      <g className="lx-scene__mid">
        {g.bands.slice(0, 3).map((d, i) => (
          <path key={i} d={d} fill={i % 2 ? hatch : cross} className="lx-scene__shade" />
        ))}
        {g.portals.slice(1, 3).map((p, i) => (
          <g key={i}>
            <path d={p.piers} fill={hatch} className="lx-scene__shade" />
            <path {...D} d={p.frame} />
            <path {...D} d={p.voussoirs} />
          </g>
        ))}
        <path {...D} d={g.gallery} />
        <path d={g.flyR.soffit} fill={hatch} className="lx-scene__shade" />
        <path {...D} d={g.flyR.treads} />
        <path d={g.stair.risers} fill={hatch} className="lx-scene__shade lx-scene__shade--soft" />
        <path {...D} d={g.stair.treads} />
        <path {...D} d={g.stair.rails} />
        {RUNG_TREADS.map((t, i) => {
          const p = g.stair.nosings[t]!;
          return (
            <g
              key={t}
              className={`lx-scene__rung${i === activeRung ? ' is-active' : ''}${i < activeRung ? ' is-past' : ''}`}
              transform={`translate(${p[0] - 46} ${p[1] - 10})`}
            >
              <path {...D} d="M-34 -14h40l-6 26h-28z" />
              <text x="-14" y="6" textAnchor="middle" className="lx-scene__numeral">
                {roman(i + 1)}
              </text>
            </g>
          );
        })}
      </g>

      <g className="lx-scene__near">
        <path d={g.portals[0]!.piers} fill={cross} className="lx-scene__shade lx-scene__shade--deep" />
        <path {...D} d={g.portals[0]!.frame} />
        <path {...D} d={g.portals[0]!.voussoirs} />
        <path d={g.flyL.soffit} fill={cross} className="lx-scene__shade" />
        <path {...D} d={g.flyL.treads} />
        {g.chains.map((d, i) => (
          <path key={i} {...D} d={d} className="lx-draw lx-scene__iron" />
        ))}
      </g>
    </svg>
  );
}
