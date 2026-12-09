/**
 * The motif of each display ad on /services: information drawn from the destination's own facts (a plat of lots, the
 * seven pipeline steps, a cab rank, nine spheres to scale, a twelve-month cycle) or, for the two destinations that are
 * about a thing you look at, a found picture treated in that site's palette (public/hubs, recipes beside it).
 * All `aria-hidden`: the entry's text carries the meaning.
 */
import type { ServiceId } from './identities';

/** The nine courses' sphere diameters in millimetres, in running order (components/rebar-rutabaga/copy.ts; a test compares). */
export const REBAR_DIAMETERS_MM = [2, 26, 22, 38, 30, 6, 34, 28, 8] as const;

const INK = 'var(--chip-ink)';
const ACCENT = 'var(--chip-accent)';

function Homes() {
  // A four-by-three plat: twelve lots on two streets, one lot filled.
  const lots: React.JSX.Element[] = [];
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      const filled = r === 1 && c === 2;
      lots.push(
        <rect
          key={`${r}${c}`}
          x={22 + c * 50}
          y={14 + r * 30 + (r > 0 ? 4 : 0)}
          width="42"
          height="24"
          fill={filled ? ACCENT : 'none'}
          stroke={filled ? ACCENT : INK}
          strokeWidth="1.5"
          pathLength={1}
          className={filled ? undefined : 'hub-draw'}
        />,
      );
    }
  }
  return (
    <svg viewBox="0 0 240 118" aria-hidden="true" className="hs-motif">
      {lots}
      <path d="M22 108h200M22 104v8M222 104v8" stroke={INK} strokeWidth="1" fill="none" />
    </svg>
  );
}

function Ladder() {
  // Seven rungs, the third lit: the seven-step pipeline. The lit rung is also the longer, thicker one.
  return (
    <svg viewBox="0 0 240 118" aria-hidden="true" className="hs-motif">
      <path d="M78 6V112M162 6V112" stroke={INK} strokeWidth="3" fill="none" pathLength={1} className="hub-draw" />
      {Array.from({ length: 7 }, (_, i) => {
        const y = 16 + i * 14;
        return i === 2 ? (
          <g key={i}>
            <path d={`M58 ${y}H182`} stroke={ACCENT} strokeWidth="6" />
            <circle cx="198" cy={y} r="5" fill={ACCENT} />
          </g>
        ) : (
          <path key={i} d={`M78 ${y}H162`} stroke={INK} strokeWidth="2" />
        );
      })}
    </svg>
  );
}

function Rideshare() {
  // The cab rank from above: seven painted bays, one car waiting in bay 3. Gilt bay lines on lacquer.
  const bays = Array.from({ length: 8 }, (_, i) => 24 + i * 27);
  return (
    <svg viewBox="0 0 240 118" aria-hidden="true" className="hs-motif">
      <path d="M24 22H213" stroke={ACCENT} strokeWidth="1.5" pathLength={1} className="hub-draw" />
      {bays.map((x) => (
        <path key={x} d={`M${x} 22V92`} stroke={ACCENT} strokeWidth="1.5" pathLength={1} className="hub-draw" />
      ))}
      <rect
        x="83"
        y="34"
        width="17"
        height="46"
        rx="5"
        fill="none"
        stroke={INK}
        strokeWidth="1.5"
        pathLength={1}
        className="hub-draw"
      />
      <path d="M85 47H98M85 68H98" stroke={INK} strokeWidth="1" />
      <path d="M24 106H213" stroke={INK} strokeWidth="1" strokeDasharray="10 8" />
    </svg>
  );
}

function Rebar() {
  // Nine spheres at 1 unit = 1 mm, standing on a baseline in running order, with a 10 mm scale bar.
  let x = 8;
  const base = 84;
  const spheres = REBAR_DIAMETERS_MM.map((d, i) => {
    const cx = x + d / 2;
    x += d + 4;
    return (
      <circle
        key={i}
        cx={cx}
        cy={base - d / 2}
        r={d / 2}
        fill="none"
        stroke={i === 3 ? ACCENT : INK}
        strokeWidth={i === 3 ? 2.4 : 1.4}
        pathLength={1}
        className="hub-draw"
      />
    );
  });
  return (
    <svg viewBox="0 0 240 118" aria-hidden="true" className="hs-motif">
      {spheres}
      <path d={`M8 ${base + 1}H232`} stroke={INK} strokeWidth="1" />
      <path d="M8 104h10M8 100v8M18 100v8" stroke={ACCENT} strokeWidth="1.5" fill="none" />
      <text x="24" y="109" fontSize="15" fill="var(--chip-muted)" fontFamily="'DM Mono', monospace">
        10 mm
      </text>
    </svg>
  );
}

function Med() {
  // A twelve-tick cycle ring with one tick longer.
  return (
    <svg viewBox="0 0 240 118" aria-hidden="true" className="hs-motif">
      {Array.from({ length: 12 }, (_, i) => {
        const a = (i / 12) * Math.PI * 2 - Math.PI / 2;
        const long = i === 0;
        const r1 = 34;
        const r2 = long ? 54 : 44;
        return (
          <path
            key={i}
            d={`M${120 + r1 * Math.cos(a)} ${59 + r1 * Math.sin(a)}L${120 + r2 * Math.cos(a)} ${59 + r2 * Math.sin(a)}`}
            stroke={long ? ACCENT : INK}
            strokeWidth={long ? 4 : 2}
            strokeLinecap="round"
            pathLength={1}
            className="hub-draw"
          />
        );
      })}
      <text x="120" y="64" textAnchor="middle" fontSize="16" fill={INK} fontFamily="'DM Mono', monospace">
        12
      </text>
    </svg>
  );
}

/** A treated picture at 480 and 720px: 2x in the 200px desktop ad and in a phone's full-width ad. */
function Picture({ src }: { src: string }) {
  return (
    <img
      src={`${src}-480.webp`}
      srcSet={`${src}-480.webp 480w, ${src}-720.webp 720w`}
      sizes="(max-width: 600px) calc(100vw - 64px), 176px"
      alt=""
      width={480}
      height={340}
      loading="lazy"
      decoding="async"
      className="hs-photo"
    />
  );
}

export function Motif({ id }: { id: ServiceId }) {
  switch (id) {
    case 'homes':
      return <Homes />;
    case 'rmhladder':
      return <Ladder />;
    case 'rideshare':
      return <Rideshare />;
    case 'restaurant':
      return <Rebar />;
    case 'medschools':
      return <Med />;
    case 'cars':
      return <Picture src="/hubs/bentley" />;
    case 'fashion':
      return <Picture src="/hubs/velvet" />;
  }
}
