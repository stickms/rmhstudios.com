/**
 * Rink — the Cursor Curling sheet as SVG: the house's rings, the launch line, every stone, the aim preview, the drag
 * line and the sweep zone.
 *
 * Presentational only: it draws what it is given and owns no timer, no frame loop and no pointer handler. SVG, not
 * canvas, so nothing renders at rest. A stone is a solid disc in the player's colour with their initial, so colour
 * is never the only mark of whose it is.
 */

import {
  CU_BULLSEYE_RADIUS,
  CU_HEIGHT,
  CU_HOUSE_CENTER,
  CU_HOUSE_RADIUS,
  CU_INNER_RADIUS,
  CU_LAUNCH_X,
  CU_LAUNCH_Y,
  CU_LAUNCH_ZONE_Y,
  CU_OUTER_RADIUS,
  CU_STONE_RADIUS,
  CU_SWEEP_ZONE_RADIUS,
  CU_WIDTH,
  type Point,
} from '@/lib/rmhbox/cursor-curling/physics';

/** One colour per seat, from the app tier's own palette. */
export const STONE_COLORS: readonly string[] = [
  'var(--app-accent)',
  'var(--app-success)',
  'var(--app-warning)',
  'var(--app-danger)',
  'var(--app-info)',
  'var(--app-rare)',
  'var(--app-text)',
  'var(--app-text-muted)',
];

export interface RinkStone {
  userId: string;
  x: number;
  y: number;
  inPlay: boolean;
}

export interface RinkProps {
  stones: readonly RinkStone[];
  /** Seat number of a player (picks the colour). */
  seatOf: (userId: string) => number;
  initialOf: (userId: string) => string;
  /** Spoken description of the whole sheet. */
  label: string;
  /** `house` shows just the target, for the history. */
  crop?: 'rink' | 'house';
  /** The aim preview: where the stone will start to go. */
  preview?: readonly Point[] | null;
  /** The drag-back line from where the pointer went down to where it is. */
  pull?: { from: Point; to: Point } | null;
  /** The moving stone and the way it is heading, for the sweep zone. */
  sweepZone?: { x: number; y: number; heading: number } | null;
  /** Players whose stone is the closest to the button (outlined). */
  closestUserIds?: readonly string[];
  className?: string;
}

function zonePath(cx: number, cy: number, heading: number): string {
  const r = CU_SWEEP_ZONE_RADIUS;
  const a0 = heading - Math.PI / 2;
  const a1 = heading + Math.PI / 2;
  const x0 = cx + r * Math.cos(a0);
  const y0 = cy + r * Math.sin(a0);
  const x1 = cx + r * Math.cos(a1);
  const y1 = cy + r * Math.sin(a1);
  return `M ${x0.toFixed(1)} ${y0.toFixed(1)} A ${r} ${r} 0 0 1 ${x1.toFixed(1)} ${y1.toFixed(1)} Z`;
}

export default function Rink({
  stones,
  seatOf,
  initialOf,
  label,
  crop = 'rink',
  preview = null,
  pull = null,
  sweepZone = null,
  closestUserIds = [],
  className = '',
}: RinkProps) {
  const viewBox =
    crop === 'house'
      ? `${CU_HOUSE_CENTER.x - CU_HOUSE_RADIUS - 14} ${CU_HOUSE_CENTER.y - CU_HOUSE_RADIUS - 14} ${
          (CU_HOUSE_RADIUS + 14) * 2
        } ${(CU_HOUSE_RADIUS + 14) * 2}`
      : `0 0 ${CU_WIDTH} ${CU_HEIGHT}`;

  return (
    <svg
      viewBox={viewBox}
      role="img"
      aria-label={label}
      className={`block h-auto w-full ${className}`}
      data-testid="cc-rink"
    >
      <rect width={CU_WIDTH} height={CU_HEIGHT} fill="var(--app-bg-subtle)" stroke="var(--app-border)" />
      {crop === 'rink' && (
        <line
          x1={0}
          x2={CU_WIDTH}
          y1={CU_LAUNCH_ZONE_Y}
          y2={CU_LAUNCH_ZONE_Y}
          stroke="var(--app-border-bright)"
          strokeDasharray="6 6"
        />
      )}
      <g fill="none" stroke="var(--app-border-bright)" strokeWidth={1.5}>
        <circle cx={CU_HOUSE_CENTER.x} cy={CU_HOUSE_CENTER.y} r={CU_HOUSE_RADIUS} />
        <circle cx={CU_HOUSE_CENTER.x} cy={CU_HOUSE_CENTER.y} r={CU_OUTER_RADIUS} />
        <circle cx={CU_HOUSE_CENTER.x} cy={CU_HOUSE_CENTER.y} r={CU_INNER_RADIUS} />
        <circle cx={CU_HOUSE_CENTER.x} cy={CU_HOUSE_CENTER.y} r={CU_BULLSEYE_RADIUS} />
      </g>
      <circle cx={CU_HOUSE_CENTER.x} cy={CU_HOUSE_CENTER.y} r={2} fill="var(--app-text-muted)" />

      {crop === 'rink' && (
        <circle
          cx={CU_LAUNCH_X}
          cy={CU_LAUNCH_Y}
          r={CU_STONE_RADIUS + 4}
          fill="none"
          stroke="var(--app-border-bright)"
          strokeDasharray="3 4"
        />
      )}

      {sweepZone && (
        <path
          d={zonePath(sweepZone.x, sweepZone.y, sweepZone.heading)}
          fill="none"
          stroke="var(--app-text-muted)"
          strokeDasharray="5 5"
          data-testid="cc-sweep-zone"
        />
      )}

      {preview && preview.length > 1 && (
        <polyline
          points={preview.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ')}
          fill="none"
          stroke="var(--app-text)"
          strokeWidth={2}
          strokeDasharray="2 6"
          strokeLinecap="round"
          data-testid="cc-preview"
        />
      )}

      {pull && (
        <line
          x1={pull.from[0]}
          y1={pull.from[1]}
          x2={pull.to[0]}
          y2={pull.to[1]}
          stroke="var(--app-text-muted)"
          strokeWidth={2}
          data-testid="cc-pull"
        />
      )}

      {stones.map((stone, i) => {
        if (!stone.inPlay) return null;
        const color = STONE_COLORS[seatOf(stone.userId) % STONE_COLORS.length]!;
        const closest = closestUserIds.includes(stone.userId);
        return (
          <g key={`${stone.userId}-${i}`} data-testid="cc-stone">
            <circle
              cx={stone.x}
              cy={stone.y}
              r={CU_STONE_RADIUS}
              fill={color}
              stroke={closest ? 'var(--app-text)' : 'var(--app-bg)'}
              strokeWidth={closest ? 3 : 2}
            />
            <text
              x={stone.x}
              y={stone.y}
              textAnchor="middle"
              dominantBaseline="central"
              fontSize={13}
              fontWeight={600}
              fill="var(--app-bg)"
              aria-hidden="true"
            >
              {initialOf(stone.userId)}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
