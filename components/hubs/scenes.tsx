/**
 * The seven scenes of the Ventures drawer: information graphics drawn from true facts of each brand (the six campuses at
 * their real coordinates, a hundred Senate seats, the twelve fields), plus the one found picture (the gold solidus of
 * RMH Capital). Each is `aria-hidden`: the folder's text carries the meaning. They are the print that stands up out of the
 * folder; the print moves, its drawing does not.
 */
import { CAMPUS_COORDS, FIELD_CODES } from './data';
import type { VentureTab } from './identities';

/** Two decimals. The last digits of a sine differ between engines, and a drawing must hydrate as the server drew it. */
const r2 = (n: number) => Math.round(n * 100) / 100;

/** A spike of a neuron's membrane potential (mV), 120 samples: rest, rise, fall, undershoot, recovery. */
export function actionPotential(): number[] {
  const out: number[] = [];
  for (let i = 0; i < 120; i++) {
    let v = -70;
    if (i >= 28 && i < 33) v = -70 + ((i - 28) / 5) * 22;
    else if (i >= 33 && i < 38) v = -48 + ((i - 33) / 5) * 88;
    else if (i >= 38 && i < 46) v = 40 - ((i - 38) / 8) * 125;
    else if (i >= 46) v = -70 - 15 * Math.exp(-(i - 46) / 9);
    out.push(v);
  }
  return out;
}

/** Eight channels of tick marks from a seeded generator, so the raster is the same on every render. */
export function raster(rows = 8, seed = 7): number[][] {
  let s = seed;
  const rnd = () => {
    s = (s * 1664525 + 1013904223) % 4294967296;
    return s / 4294967296;
  };
  return Array.from({ length: rows }, (_, r) => {
    const n = 12 + ((r * 5) % 9);
    return Array.from({ length: n }, () => Math.round(rnd() * 320 + 20)).sort((a, b) => a - b);
  });
}

/** A hundred seats in five arcs, ordered by angle so that the left half and the right half are fifty each. */
export function hemicycle(): { x: number; y: number; left: boolean }[] {
  const rows = [12, 16, 20, 24, 28];
  const seats: { x: number; y: number; a: number }[] = [];
  rows.forEach((n, k) => {
    const r = 58 + k * 22;
    for (let i = 0; i < n; i++) {
      const a = Math.PI - (i / (n - 1)) * Math.PI;
      seats.push({ x: r2(180 + r * Math.cos(a)), y: r2(200 - r * Math.sin(a)), a });
    }
  });
  seats.sort((p, q) => q.a - p.a || p.y - q.y);
  return seats.map((s, i) => ({ x: s.x, y: s.y, left: i < 50 }));
}

const plate = (code: string) => {
  const c = CAMPUS_COORDS[code]!;
  return { x: r2(((c.lon + 180) / 360) * 1000), y: r2(((90 - c.lat) / 180) * 500) };
};

/** Label placement per campus, so the two Atlantic neighbours do not collide. */
const PIN_LABEL: Record<string, { dx: number; dy: number; anchor: 'start' | 'middle' | 'end' }> = {
  'ASH-01': { dx: 0, dy: -30, anchor: 'middle' },
  'DUB-02': { dx: -14, dy: -26, anchor: 'end' },
  'FRA-03': { dx: 16, dy: 46, anchor: 'start' },
  'SIN-01': { dx: 0, dy: -30, anchor: 'middle' },
  'PDX-01': { dx: 0, dy: 56, anchor: 'middle' },
  'GRU-01': { dx: 0, dy: -30, anchor: 'middle' },
};

function Draw(props: React.SVGProps<SVGPathElement>) {
  return <path {...props} />;
}

function Capital() {
  return (
    <img src="/hubs/solidus.webp" alt="" width={360} height={360} loading="lazy" decoding="async" className="hv-coin" suppressHydrationWarning />
  );
}

function Adaptive() {
  const v = actionPotential();
  const pts = v.map((m, i) => `${(20 + i * 2.8).toFixed(1)},${(210 - ((m + 90) / 140) * 170).toFixed(1)}`).join(' ');
  const y = (m: number) => 210 - ((m + 90) / 140) * 170;
  return (
    <svg viewBox="0 0 360 240" role="presentation" aria-hidden="true" className="hv-scene">
      <g className="hv-hair">
        <line x1="20" x2="350" y1={y(-70)} y2={y(-70)} strokeDasharray="2 4" />
        <line x1="20" x2="350" y1={y(40)} y2={y(40)} strokeDasharray="2 4" />
        <line x1="20" x2="20" y1="30" y2="220" />
        <line x1="20" x2="350" y1="220" y2="220" />
      </g>
      <polyline
        points={pts}
        fill="none"
        stroke="var(--chip-accent)"
        strokeWidth="2"
        strokeLinejoin="round"
       
      />
      <g className="hv-label" fontSize="12">
        <text x="26" y={y(40) - 6}>
          +40 mV
        </text>
        <text x="26" y={y(-70) + 15}>
          −70 mV
        </text>
        <text x="350" y="236" textAnchor="end">
          1 ms
        </text>
      </g>
    </svg>
  );
}

function Datacenter() {
  const lon = [-150, -120, -90, -60, -30, 0, 30, 60, 90, 120, 150];
  const lat = [-60, -30, 0, 30, 60];
  return (
    <svg
      viewBox="90 40 800 320"
      role="presentation"
      aria-hidden="true"
      className="hv-scene"
      style={{ '--vb': 800 } as React.CSSProperties}
    >
      <g className="hv-hair" strokeWidth="1.5">
        {lon.map((l) => (
          <line key={l} x1={((l + 180) / 360) * 1000} x2={((l + 180) / 360) * 1000} y1="0" y2="500" />
        ))}
        {lat.map((l) => (
          <line key={l} x1="0" x2="1000" y1={((90 - l) / 180) * 500} y2={((90 - l) / 180) * 500} />
        ))}
      </g>
      {Object.keys(CAMPUS_COORDS).map((code) => {
        const p = plate(code);
        const l = PIN_LABEL[code]!;
        return (
          <g key={code}>
            <circle
              cx={p.x}
              cy={p.y}
              r="22"
              fill="none"
              stroke="var(--chip-accent)"
              strokeWidth="3"
             
            />
            <circle cx={p.x} cy={p.y} r="9" fill="var(--chip-accent)" />
            <text
              x={p.x + l.dx}
              y={p.y + l.dy}
              textAnchor={l.anchor}
              fontSize="30"
              className="hv-label"
              fill="var(--chip-ink)"
            >
              {code}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

function Deeplink() {
  const rows = raster();
  return (
    <svg viewBox="0 0 360 240" role="presentation" aria-hidden="true" className="hv-scene">
      {rows.map((ticks, r) => {
        const y = 36 + r * 25;
        return (
          <g key={r}>
            <line x1="20" x2="350" y1={y + 9} y2={y + 9} className="hv-hair" />
            <Draw
              d={ticks.map((x) => `M${x} ${y}v18`).join('')}
              fill="none"
              stroke="var(--chip-accent)"
              strokeWidth="2"
            />
            <text x="2" y={y + 14} fontSize="12" className="hv-label">
              {r + 1}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

function Pmc() {
  const node = (x: number, y: number, w: number, label: string) => (
    <g>
      <rect x={x} y={y} width={w} height="34" fill="none" stroke="var(--chip-ink)" strokeWidth="1.5" />
      <text
        x={x + w / 2}
        y={y + 22}
        textAnchor="middle"
        fontSize="13"
        className="hv-label"
        fill="var(--chip-ink)"
        letterSpacing="2"
      >
        {label}
      </text>
    </g>
  );
  return (
    <svg viewBox="0 0 360 240" role="presentation" aria-hidden="true" className="hv-scene">
      <Draw
        d="M180 74V110M60 110H300M60 110V140M180 110V140M300 110V140"
        fill="none"
        stroke="var(--chip-ink)"
        strokeWidth="1.5"
      />
      {node(110, 40, 140, 'COMMAND')}
      {node(20, 140, 80, 'OPS')}
      {node(140, 140, 80, 'INTEL')}
      {node(260, 140, 80, 'LOG')}
    </svg>
  );
}

function Elections() {
  const seats = hemicycle();
  return (
    <svg viewBox="0 0 360 240" role="presentation" aria-hidden="true" className="hv-scene">
      {seats.map((s, i) =>
        s.left ? (
          <circle key={i} cx={s.x} cy={s.y} r="4.6" fill="var(--chip-ink)" />
        ) : (
          <rect
            key={i}
            x={r2(s.x - 4.2)}
            y={r2(s.y - 4.2)}
            width="8.4"
            height="8.4"
            fill="none"
            stroke="var(--chip-ink)"
            strokeWidth="1.8"
           
          />
        ),
      )}
      <text x="180" y="226" textAnchor="middle" fontSize="12" className="hv-label">
        100
      </text>
    </svg>
  );
}

const CHORDS: [string, string][] = [
  ['MATH', 'COMP'],
  ['COMP', 'NEUR'],
  ['PHYS', 'ENGI'],
  ['EART', 'PHYS'],
  ['CHEM', 'BIOC'],
  ['BIOC', 'MEDI'],
  ['MEDI', 'PSYC'],
  ['PSYC', 'SOCI'],
  ['NEUR', 'PSYC'],
  ['EART', 'SOCI'],
  ['ECON', 'SOCI'],
];

function Research() {
  const at = (i: number, r: number) => {
    const a = -Math.PI / 2 + (i / FIELD_CODES.length) * Math.PI * 2;
    return { x: r2(180 + r * Math.cos(a)), y: r2(122 + r * Math.sin(a)) };
  };
  const idx = (code: string) => FIELD_CODES.findIndex((c) => c === code);
  return (
    <svg viewBox="0 0 360 240" role="presentation" aria-hidden="true" className="hv-scene">
      <circle cx="180" cy="122" r="86" fill="none" className="hv-hair" />
      {CHORDS.map(([a, b]) => {
        const p = at(idx(a), 86);
        const q = at(idx(b), 86);
        return (
          <Draw
            key={a + b}
            d={`M${p.x} ${p.y}Q180 122 ${q.x} ${q.y}`}
            fill="none"
            stroke="var(--chip-ink)"
            strokeWidth="1"
          />
        );
      })}
      {FIELD_CODES.map((code, i) => {
        const p = at(i, 86);
        const t = at(i, 104);
        return (
          <g key={code}>
            {/* One field in the wax colour, larger: the seal on the folder. */}
            <circle cx={p.x} cy={p.y} r={i === 0 ? 6 : 3.5} fill={i === 0 ? 'var(--chip-accent)' : 'var(--chip-ink)'} />
            <text x={t.x} y={t.y + 3.5} textAnchor="middle" fontSize="11" className="hv-label" fill="var(--chip-ink)">
              {code}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

const SCENES: Record<VentureTab, () => React.JSX.Element> = {
  'rmh-capital': Capital,
  'adaptive-intelligence': Adaptive,
  'rmh-datacenter': Datacenter,
  deeplink: Deeplink,
  'rmh-pmc': Pmc,
  elections: Elections,
  'rmh-research': Research,
};

export function Scene({ id }: { id: VentureTab }) {
  const S = SCENES[id];
  return <S />;
}
