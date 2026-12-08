/**
 * The arc scene's still: the same paper ribbon and six stations, flat, in SVG. What the server sends and what every
 * device without the live scene keeps. Decorative (`aria-hidden`): the station names are the page's own text.
 */
import { useId } from 'react';
import { BUSINESS_IDS } from '../../content/businesses';
import { ARC_FROM, ARC_TO, arcColor } from '../../ui/arc-math';
import { OVERHANG, rideStation, stillPoint } from './ribbon-math';

const COUNT = BUSINESS_IDS.length;
const W = 600;
const H = 170;
const PAD = 26;
const BAND = 9;

const r1 = (n: number) => Math.round(n * 10) / 10;

function band(): string {
  const from = -OVERHANG;
  const to = COUNT - 1 + OVERHANG;
  const top: string[] = [];
  const bottom: string[] = [];
  const n = 60;
  for (let i = 0; i <= n; i++) {
    const s = from + ((to - from) * i) / n;
    const [x, y] = stillPoint(s, COUNT, W, H, PAD);
    top.push(`${r1(x)} ${r1(y - BAND / 2)}`);
    bottom.unshift(`${r1(x)} ${r1(y + BAND / 2)}`);
  }
  return `M${top.join('L')}L${bottom.join('L')}Z`;
}

function line(): string {
  const from = -OVERHANG * 0.6;
  const to = COUNT - 1 + OVERHANG * 0.6;
  const pts: string[] = [];
  const n = 60;
  for (let i = 0; i <= n; i++) {
    const [x, y] = stillPoint(from + ((to - from) * i) / n, COUNT, W, H, PAD);
    pts.push(`${r1(x)} ${r1(y)}`);
  }
  return `M${pts.join('L')}`;
}

const BAND_D = band();
const LINE_D = line();

/** One station's width in the still's units. */
const STATION_W = (W - 2 * PAD) / (COUNT - 1 + 2 * OVERHANG);

/**
 * The box the still shows: the whole ribbon, or (with `span`) the same stretch the live camera rides, about `span`
 * stations wide around the point it looks at (`rideStation`), covering its host.
 */
function viewOf(current: number | undefined, span: number | undefined): { box: string; fit: string } {
  if (!span || !(span > 0)) return { box: `0 0 ${W} ${H}`, fit: 'xMidYMid meet' };
  const s = rideStation(Math.min(COUNT - 1, Math.max(0, current ?? 0)), COUNT, span);
  const [cx, cy] = stillPoint(s, COUNT, W, H, PAD);
  const w = span * STATION_W;
  const h = w / 2;
  return { box: `${r1(cx - w / 2)} ${r1(cy - h * 0.55)} ${r1(w)} ${r1(h)}`, fit: 'xMidYMid slice' };
}

export interface ArcStillProps {
  /** The station drawn raised and inked. */
  current?: number;
  /** Show only about this many stations around the current one, as the live scene's `span` does. */
  span?: number;
  className?: string;
}

export function ArcStill({ current, span, className = '' }: ArcStillProps) {
  const grad = `rc-arcstill-${useId().replace(/[^a-zA-Z0-9_-]/g, '')}`;
  const view = viewOf(current, span);
  return (
    <svg
      className={`rc-scene-svg rc-arc-still ${className}`.trim()}
      viewBox={view.box}
      preserveAspectRatio={view.fit}
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <linearGradient id={grad} x1="0" x2="1" y1="0" y2="0">
          <stop offset="0" stopColor={ARC_FROM} />
          <stop offset="1" stopColor={ARC_TO} />
        </linearGradient>
      </defs>
      <path d={BAND_D} className="rc-arc-still-band" />
      <path d={LINE_D} fill="none" stroke={`url(#${grad})`} strokeWidth="1.4" />
      {BUSINESS_IDS.map((id, i) => {
        const [x, y] = stillPoint(i, COUNT, W, H, PAD);
        const on = current === i;
        const lift = on ? 16 : 0;
        return (
          <g key={id}>
            {on ? (
              <path d={`M${r1(x)} ${r1(y)}V${r1(y - lift)}`} stroke={arcColor(i, COUNT - 1)} strokeWidth="1" />
            ) : null}
            <circle
              cx={r1(x)}
              cy={r1(y - lift)}
              r={on ? 7.5 : 5.5}
              className={on ? undefined : 'rc-arc-still-token'}
              fill={on ? arcColor(i, COUNT - 1) : undefined}
            />
          </g>
        );
      })}
    </svg>
  );
}
