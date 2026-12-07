/**
 * The academy's ornament, engraved in inline SVG: cartouche corners, a shell
 * crest, rosettes, an acanthus rule, the wax seal, the armillary sphere and a
 * marbled endpaper. Every piece is decoration (`aria-hidden`), drawn in
 * `currentColor` strokes so the sheet sets its metal (gilt on walnut, sepia on
 * vellum), and every stroke that may be engraved in by motion carries
 * `pathLength="1"` and the class `orn-draw` (motion/reveals.ts, or `--p` inside
 * a pinned scene). Nothing here sits under body text: frames go around it,
 * endpapers and rules go between sections.
 */
import { useId, type ReactNode } from 'react';

const D = { pathLength: 1, className: 'orn-draw' } as const;

/** I, II, III … for plate and division numbers. */
export function roman(n: number): string {
  const table: [number, string][] = [
    [1000, 'M'], [900, 'CM'], [500, 'D'], [400, 'CD'], [100, 'C'], [90, 'XC'],
    [50, 'L'], [40, 'XL'], [10, 'X'], [9, 'IX'], [5, 'V'], [4, 'IV'], [1, 'I'],
  ];
  let out = '';
  let left = Math.max(0, Math.floor(n));
  for (const [v, s] of table) {
    while (left >= v) {
      out += s;
      left -= v;
    }
  }
  return out;
}

/* ── frame corners ───────────────────────────────────────────────────────── */

/**
 * One corner of an engraved cartouche, drawn for the top-left (start) corner:
 * a stepped double frame, a volute, two acanthus leaves running along the
 * edges and a bead. `.orn-corner--te/bs/be` mirror it in CSS (logical, so
 * Arabic mirrors the frame with the page).
 */
export function Corner({ className = '' }: { className?: string }) {
  return (
    <svg className={`orn-corner ${className}`.trim()} viewBox="0 0 120 120" fill="none" stroke="currentColor" aria-hidden="true">
      <path {...D} strokeWidth="1.6" d="M4 120 V40 H16 V16 H40 V4 H120" />
      <path {...D} strokeWidth="0.8" d="M11 120 V46 H23 V23 H46 V11 H120" />
      <path {...D} strokeWidth="1.2" d="M27 27 C45 21 58 33 52 46 C48 55 37 55 35 47 C33 41 39 36 44 40" />
      <path {...D} strokeWidth="1" d="M52 19 C62 9 78 9 86 17 C78 15 72 19 70 25 C78 21 86 23 90 29 C80 27 72 31 68 37" />
      <path {...D} strokeWidth="1" d="M19 52 C9 62 9 78 17 86 C15 78 19 72 25 70 C21 78 23 86 29 90 C27 80 31 72 37 68" />
      <path {...D} strokeWidth="0.8" d="M70 25 C88 31 100 19 114 23" />
      <path {...D} strokeWidth="0.8" d="M25 70 C31 88 19 100 23 114" />
      <path {...D} strokeWidth="0.6" d="M58 30 C64 26 70 28 72 32 M30 58 C26 64 28 70 32 72" />
      <circle cx="16" cy="16" r="2.6" fill="currentColor" stroke="none" />
      <circle cx="96" cy="23" r="1.6" fill="currentColor" stroke="none" />
      <circle cx="23" cy="96" r="1.6" fill="currentColor" stroke="none" />
    </svg>
  );
}

/** A scallop shell flanked by C-scrolls: the crest over a cartouche. */
export function Crest({ className = '' }: { className?: string }) {
  const rays = Array.from({ length: 11 }, (_, i) => {
    const a = Math.PI * (0.12 + (0.76 * i) / 10);
    return `M80 52 L${(80 - Math.cos(a) * 34).toFixed(1)} ${(52 - Math.sin(a) * 34).toFixed(1)}`;
  }).join(' ');
  return (
    <svg className={`orn-crest ${className}`.trim()} viewBox="0 0 160 60" fill="none" stroke="currentColor" aria-hidden="true">
      <path {...D} strokeWidth="1.4" d="M46 52 C46 24 62 14 80 14 C98 14 114 24 114 52 Z" />
      <path {...D} strokeWidth="0.7" d={rays} />
      <path {...D} strokeWidth="1.2" d="M46 52 C34 52 26 44 28 36 C30 29 39 29 40 35 C41 39 37 41 35 39" />
      <path {...D} strokeWidth="1.2" d="M114 52 C126 52 134 44 132 36 C130 29 121 29 120 35 C119 39 123 41 125 39" />
      <path {...D} strokeWidth="0.9" d="M6 56 C20 56 30 50 40 44 M154 56 C140 56 130 50 120 44" />
      <circle cx="80" cy="52" r="3" fill="currentColor" stroke="none" />
    </svg>
  );
}

/**
 * An engraved cartouche: four corners and an optional crest around `children`,
 * over a double rule drawn in CSS. Ornament stays in the border band; the
 * content area is plain ground.
 */
export function Cartouche({
  children,
  className = '',
  crest = false,
  as: Tag = 'div',
}: {
  children: ReactNode;
  className?: string;
  crest?: boolean;
  as?: 'div' | 'header' | 'section' | 'figure';
}) {
  return (
    <Tag className={`cartouche ${className}`.trim()}>
      <span className="cartouche-orn" aria-hidden="true" data-rv="draw">
        <Corner className="orn-corner--ts" />
        <Corner className="orn-corner--te" />
        <Corner className="orn-corner--bs" />
        <Corner className="orn-corner--be" />
        {crest ? <Crest /> : null}
      </span>
      <div className="cartouche-body">{children}</div>
    </Tag>
  );
}

/* ── rosettes and rules ──────────────────────────────────────────────────── */

/** A compass rosette of `petals` petals in two rings. */
export function Rosette({ petals = 12, className = '' }: { petals?: number; className?: string }) {
  const petal = (r: number, w: number) => `M0 0 C${r * 0.3} ${-w}, ${r * 0.75} ${-w}, ${r} 0 C${r * 0.75} ${w}, ${r * 0.3} ${w}, 0 0 Z`;
  return (
    <svg className={`orn-rosette ${className}`.trim()} viewBox="-50 -50 100 100" fill="none" stroke="currentColor" aria-hidden="true">
      <circle {...D} r="47" strokeWidth="1.2" />
      <circle {...D} r="43" strokeWidth="0.5" />
      <g strokeWidth="0.9">
        {Array.from({ length: petals }, (_, i) => (
          <path key={`o${i}`} {...D} d={petal(40, 7)} transform={`rotate(${(360 / petals) * i})`} />
        ))}
      </g>
      <g strokeWidth="0.7">
        {Array.from({ length: petals }, (_, i) => (
          <path key={`i${i}`} {...D} d={petal(22, 5)} transform={`rotate(${(360 / petals) * (i + 0.5)})`} />
        ))}
      </g>
      <circle r="6" fill="currentColor" stroke="none" />
      <circle {...D} r="11" strokeWidth="0.8" />
    </svg>
  );
}

/** The acanthus rule between sections: two rules meeting a rosette in scrolling leaves. */
export function AcanthusRule({ className = '' }: { className?: string }) {
  return (
    <div className={`orn-rule ${className}`.trim()} aria-hidden="true" data-rv="draw">
      <i className="orn-rule-line" />
      <svg viewBox="0 0 220 40" fill="none" stroke="currentColor">
        <path {...D} strokeWidth="1" d="M2 20 C30 20 44 8 62 10 C76 12 80 24 72 28 C66 31 60 26 64 21" />
        <path {...D} strokeWidth="1" d="M218 20 C190 20 176 8 158 10 C144 12 140 24 148 28 C154 31 160 26 156 21" />
        <path {...D} strokeWidth="0.8" d="M40 22 C52 30 66 34 84 26 M180 22 C168 30 154 34 136 26" />
        <path {...D} strokeWidth="0.7" d="M84 20 C88 12 96 10 98 16 M136 20 C132 12 124 10 122 16" />
        <circle {...D} cx="110" cy="20" r="11" strokeWidth="1.1" />
        <circle {...D} cx="110" cy="20" r="6" strokeWidth="0.8" />
        <circle cx="110" cy="20" r="2.4" fill="currentColor" stroke="none" />
      </svg>
      <i className="orn-rule-line" />
    </div>
  );
}

/* ── the wax seal ────────────────────────────────────────────────────────── */

/** A wax blob's outline: a circle with a slow, fixed wobble, so every seal is the same seal. */
function blob(r: number): string {
  const pts: string[] = [];
  const n = 48;
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2;
    const k = 1 + 0.045 * Math.sin(5 * a + 0.6) + 0.03 * Math.sin(11 * a + 2.1) + 0.02 * Math.sin(17 * a);
    pts.push(`${(Math.cos(a) * r * k).toFixed(2)} ${(Math.sin(a) * r * k).toFixed(2)}`);
  }
  return `M${pts.join(' L')} Z`;
}
const BLOB = blob(46);

/**
 * The academy's wax seal: oxblood wax, a raised ring with the motto around it
 * and the monogram in the middle. `label` is the ring text (already
 * translated by the caller); the seal is decoration, so it is `aria-hidden`.
 */
export function Seal({ label, monogram = 'R', className = '', rv = true }: { label: string; monogram?: string; className?: string; rv?: boolean }) {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const wax = `sealwax-${uid}`;
  const ring = `sealring-${uid}`;
  return (
    <svg className={`seal ${className}`.trim()} viewBox="-50 -50 100 100" aria-hidden="true" data-rv={rv ? 'seal' : undefined}>
      <defs>
        <radialGradient id={wax} cx="38%" cy="32%" r="75%">
          <stop offset="0" style={{ stopColor: 'var(--wax-hi)' }} />
          <stop offset="0.55" style={{ stopColor: 'var(--wax)' }} />
          <stop offset="1" style={{ stopColor: 'var(--wax-lo)' }} />
        </radialGradient>
        <path id={ring} d="M0 -31 A31 31 0 1 1 -0.01 -31" />
      </defs>
      <path d={BLOB} fill={`url(#${wax})`} />
      <circle r="38" fill="none" style={{ stroke: 'var(--wax-lo)' }} strokeWidth="2.4" opacity="0.7" />
      <circle r="37" fill="none" style={{ stroke: 'var(--wax-hi)' }} strokeWidth="0.8" opacity="0.6" />
      <circle r="24" fill="none" style={{ stroke: 'var(--wax-lo)' }} strokeWidth="1.6" opacity="0.8" />
      <text className="seal-ring" style={{ fill: 'var(--wax-hi)' }}>
        <textPath href={`#${ring}`} startOffset="0">
          {label}
        </textPath>
      </text>
      <text className="seal-mono" y="10" textAnchor="middle" style={{ fill: 'var(--wax-hi)' }}>
        {monogram}
      </text>
    </svg>
  );
}

/* ── the armillary sphere ────────────────────────────────────────────────── */

/**
 * An engraved armillary sphere on a baroque stand: the frontispiece device.
 * Its rings are groups the sheet can turn (`.arm-ring--*`, from `--p` inside a
 * pinned scene); every stroke draws in.
 */
export function Armillary({ className = '' }: { className?: string }) {
  const lat = [-60, -30, 0, 30, 60].map((d) => {
    const y = Math.sin((d * Math.PI) / 180) * 56;
    const rx = Math.cos((d * Math.PI) / 180) * 56;
    return <ellipse key={d} {...D} cx="0" cy={y.toFixed(1)} rx={rx.toFixed(1)} ry={(rx * 0.22).toFixed(1)} strokeWidth="0.5" />;
  });
  return (
    <svg className={`armillary ${className}`.trim()} viewBox="-200 -210 400 470" fill="none" stroke="currentColor" aria-hidden="true">
      <g className="arm-stand">
        <path {...D} strokeWidth="1.4" d="M0 150 V196 M-14 196 H14 M-10 150 H10" />
        <path {...D} strokeWidth="1.3" d="M-12 196 C-40 200 -70 214 -92 236 C-80 232 -70 236 -66 244 M12 196 C40 200 70 214 92 236 C80 232 70 236 66 244" />
        <path {...D} strokeWidth="1" d="M-66 244 C-74 250 -86 248 -88 240 C-90 232 -80 228 -76 234 M66 244 C74 250 86 248 88 240 C90 232 80 228 76 234" />
        <path {...D} strokeWidth="0.9" d="M-30 206 C-20 214 20 214 30 206 M-24 216 C-10 224 10 224 24 216" />
        <ellipse {...D} cx="0" cy="248" rx="104" ry="10" strokeWidth="1.2" />
      </g>
      <g className="arm-ring arm-ring--meridian">
        <circle {...D} r="150" strokeWidth="2" />
        <circle {...D} r="141" strokeWidth="0.7" />
        <g strokeWidth="0.6">
          {Array.from({ length: 36 }, (_, i) => {
            const a = (i * 10 * Math.PI) / 180;
            const r1 = i % 3 === 0 ? 133 : 137;
            return <path key={i} {...D} d={`M${(Math.cos(a) * r1).toFixed(1)} ${(Math.sin(a) * r1).toFixed(1)} L${(Math.cos(a) * 141).toFixed(1)} ${(Math.sin(a) * 141).toFixed(1)}`} />;
          })}
        </g>
      </g>
      <g className="arm-ring arm-ring--horizon">
        <ellipse {...D} rx="176" ry="40" strokeWidth="2.2" />
        <ellipse {...D} rx="166" ry="35" strokeWidth="0.7" />
      </g>
      <g className="arm-ring arm-ring--ecliptic">
        <g transform="rotate(-23.5)">
          <ellipse {...D} rx="140" ry="34" strokeWidth="1.6" />
          <ellipse {...D} rx="140" ry="44" strokeWidth="0.6" />
          <ellipse {...D} rx="140" ry="24" strokeWidth="0.6" />
        </g>
      </g>
      <g className="arm-ring arm-ring--colure">
        <ellipse {...D} rx="44" ry="140" strokeWidth="1.3" />
        <ellipse {...D} rx="118" ry="140" strokeWidth="0.8" />
      </g>
      <g className="arm-globe">
        <circle {...D} r="56" strokeWidth="1.4" />
        {lat}
        <ellipse {...D} rx="22" ry="56" strokeWidth="0.5" />
        <ellipse {...D} rx="44" ry="56" strokeWidth="0.5" />
      </g>
      <path {...D} strokeWidth="1.2" d="M0 -196 V150" />
      <circle cx="0" cy="-150" r="4" fill="currentColor" stroke="none" />
      <circle cx="0" cy="150" r="4" fill="currentColor" stroke="none" />
      <path {...D} strokeWidth="1" d="M-8 -196 C-8 -206 8 -206 8 -196 C8 -190 0 -186 0 -186" />
    </svg>
  );
}

/* ── the marbled endpaper ────────────────────────────────────────────────── */

/**
 * A band of marbled endpaper: bands of Prussian blue, oxblood, ochre and
 * vellum combed by turbulence. Purely decorative, drawn between sections and
 * behind the menu's frame, never under text.
 */
export function Endpaper({ className = '', seed = 7 }: { className?: string; seed?: number }) {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  return (
    <svg className={`endpaper ${className}`.trim()} preserveAspectRatio="none" viewBox="0 0 1200 160" aria-hidden="true">
      <defs>
        <linearGradient id={`ep-g-${uid}`} x1="0" y1="0" x2="0.06" y2="0.32" spreadMethod="repeat">
          <stop offset="0" style={{ stopColor: 'var(--prussian)' }} />
          <stop offset="0.22" style={{ stopColor: 'var(--prussian)' }} />
          <stop offset="0.24" style={{ stopColor: 'var(--vellum)' }} />
          <stop offset="0.36" style={{ stopColor: 'var(--ochre)' }} />
          <stop offset="0.48" style={{ stopColor: 'var(--wax)' }} />
          <stop offset="0.56" style={{ stopColor: 'var(--vellum-2)' }} />
          <stop offset="0.72" style={{ stopColor: 'var(--verdigris)' }} />
          <stop offset="0.86" style={{ stopColor: 'var(--prussian)' }} />
          <stop offset="1" style={{ stopColor: 'var(--prussian)' }} />
        </linearGradient>
        <filter id={`ep-f-${uid}`} x="0" y="0" width="100%" height="100%">
          <feTurbulence type="fractalNoise" baseFrequency="0.006 0.03" numOctaves="3" seed={seed} result="n" />
          <feDisplacementMap in="SourceGraphic" in2="n" scale="90" xChannelSelector="R" yChannelSelector="G" />
        </filter>
      </defs>
      <rect x="-60" y="-60" width="1320" height="280" fill={`url(#ep-g-${uid})`} filter={`url(#ep-f-${uid})`} />
    </svg>
  );
}
