/**
 * The folio's ornament, engraved in inline SVG: the gilt corner and the wax
 * seal, with the Roman numerals for divisions. Every piece is decoration (`aria-hidden`), drawn in
 * `currentColor` strokes so the sheet sets its metal (gilt on walnut, sepia on
 * vellum), and every stroke that may be engraved in by motion carries
 * `pathLength="1"` and the class `orn-draw` (motion/reveals.ts, or `--p` inside
 * a pinned scene). Nothing here sits under body text.
 */
import { useId } from 'react';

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
