/**
 * RMH Capital's ornament: the Palazzo's vocabulary, drawn as inline SVG.
 *
 * Struck medallions with beaded rims and laurel, the six business emblems
 * (scales, galley, key, sprout, dividers, tower), filigree corners for gilded
 * frames, an acanthus rule, a coffered ceiling and a rosette. Every piece is
 * decorative (`aria-hidden`) and frames content; nothing here ever sits under
 * body text. Strokes use `currentColor` so a frame can tint them; fills
 * reference the shared gradients in `CapitalDefs`, rendered once by the layout.
 *
 * Motion hooks: an element with `data-draw` has its strokes drawn in on scroll,
 * one with `data-strike` is struck like a coin (motion/Page.tsx). Both are
 * static and complete in server HTML.
 */
import { useId } from 'react';
import type { ReactNode } from 'react';

/* ── shared defs ─────────────────────────────────────────────────────────── */

/**
 * The gradients and the coffer pattern every ornament fills from. Rendered once,
 * at the top of the layout, in a zero-size SVG (not `display: none`, which would
 * stop the references painting in some browsers).
 */
export function CapitalDefs() {
  return (
    <svg className="rc-defs" width="0" height="0" aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id="rc-gold" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#f7e7ae" />
          <stop offset="0.28" stopColor="#d8b05a" />
          <stop offset="0.52" stopColor="#f3dc93" />
          <stop offset="0.76" stopColor="#a87b2c" />
          <stop offset="1" stopColor="#6e4b17" />
        </linearGradient>
        <radialGradient id="rc-gold-r" cx="0.38" cy="0.32" r="0.75">
          <stop offset="0" stopColor="#fbefc2" />
          <stop offset="0.4" stopColor="#dcb664" />
          <stop offset="0.8" stopColor="#9c7028" />
          <stop offset="1" stopColor="#5f3f12" />
        </radialGradient>
        <radialGradient id="rc-gold-field" cx="0.5" cy="0.42" r="0.7">
          <stop offset="0" stopColor="#e9cb7c" />
          <stop offset="0.7" stopColor="#b98b38" />
          <stop offset="1" stopColor="#87601f" />
        </radialGradient>
        <linearGradient id="rc-porphyry" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#5d2232" />
          <stop offset="1" stopColor="#2a0f17" />
        </linearGradient>
        <pattern id="rc-coffer" width="120" height="120" patternUnits="userSpaceOnUse">
          <rect width="120" height="120" fill="#341420" />
          <polygon points="10,10 110,10 94,26 26,26" fill="#6a2a3a" />
          <polygon points="10,10 26,26 26,94 10,110" fill="#4c1d29" />
          <polygon points="110,10 110,110 94,94 94,26" fill="#2b0f17" />
          <polygon points="10,110 26,94 94,94 110,110" fill="#200a10" />
          <rect x="26" y="26" width="68" height="68" fill="#1a090e" />
          <rect x="33" y="33" width="54" height="54" fill="none" stroke="#b98b38" strokeWidth="0.8" opacity="0.7" />
          <rect x="10" y="10" width="100" height="100" fill="none" stroke="#d8b05a" strokeWidth="0.6" opacity="0.55" />
          <g transform="translate(60 60)" fill="url(#rc-gold)">
            {PETALS_8.map((r) => (
              <ellipse key={r} rx="3.4" ry="10" transform={`rotate(${r}) translate(0 -9)`} />
            ))}
            <circle r="4.6" fill="#f3dc93" />
          </g>
        </pattern>
      </defs>
    </svg>
  );
}

const PETALS_8 = [0, 45, 90, 135, 180, 225, 270, 315];

/* ── emblems ─────────────────────────────────────────────────────────────── */

export type EmblemKind =
  'scales' | 'galley' | 'key' | 'sprout' | 'dividers' | 'tower' | 'hexagon' | 'book' | 'column' | 'shield';

/** Engraved line glyphs on a 100 × 100 grid. */
const EMBLEM_PATHS: Record<EmblemKind, string> = {
  scales:
    'M50 14V82M30 86h40M20 28h60M50 14l-4 7h8zM20 28 9 54h22zM80 28 69 54h22zM9 54a11 6 0 0 0 22 0M69 54a11 6 0 0 0 22 0',
  galley:
    'M12 62h76l-10 14H22zM50 62V16M50 21c15 8 23 22 23 37H50M50 16l12 4-12 4M8 87c8-5 14-5 22 0s14 5 22 0 14-5 22 0 14 5 22 0',
  key: 'M12 50a16 16 0 1 0 32 0a16 16 0 1 0-32 0M21 50a7 7 0 1 0 14 0a7 7 0 1 0-14 0M44 50h44M78 50v13h7V50M66 50v9h7v-9',
  sprout:
    'M50 88V46M50 60C34 60 23 48 23 33c15 0 27 11 27 27M50 52c0-17 11-29 27-31 0 17-11 31-27 31M28 88h44M36 88c4-6 24-6 28 0',
  dividers: 'M44 18a6 6 0 1 0 12 0a6 6 0 1 0-12 0M47 23 26 86M53 23l21 63M31 70q19 10 38 0M50 12V6',
  tower:
    'M32 88V34h36v54M27 34h46M28 34V23h8v6h8v-6h12v6h8v-6h8v11M44 88V71a6 6 0 0 1 12 0v17M43 45h5v9h-5zM52 45h5v9h-5zM24 88h52',
  hexagon: 'M50 10 86 31v38L50 90 14 69V31ZM50 30l18 10v20L50 70 32 60V40Z',
  book: 'M50 27c-10-6-24-8-38-6v58c14-2 28 0 38 6 10-6 24-8 38-6V21c-14-2-28 0-38 6zM50 27v58M20 34c8-1 16 0 22 3M20 46c8-1 16 0 22 3M58 37c6-3 14-4 22-3M58 49c6-3 14-4 22-3',
  column: 'M28 20h44M33 20c-4-5-4-9 1-9h32c5 0 5 4 1 9M36 26h28M38 26v56M46 26v56M54 26v56M62 26v56M33 82h34M27 88h46',
  shield: 'M50 10l34 12v26c0 22-14 36-34 44-20-8-34-22-34-44V22zM50 30v40M32 46h36M38 36l24 20M62 36 38 56',
};

export function Emblem({ kind, className = '' }: { kind: EmblemKind; className?: string }) {
  return (
    <svg
      className={`emblem ${className}`.trim()}
      viewBox="0 0 100 100"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      <path d={EMBLEM_PATHS[kind]} />
    </svg>
  );
}

/* ── medallion ───────────────────────────────────────────────────────────── */

const BEADS = Array.from({ length: 64 }, (_, i) => {
  const a = (i / 64) * Math.PI * 2;
  return [100 + Math.cos(a) * 91, 100 + Math.sin(a) * 91] as const;
});

/** Laurel leaves rising up both sides of the field from the foot of the coin. */
const LEAVES = Array.from({ length: 18 }, (_, i) => {
  const side = i < 9 ? -1 : 1;
  const k = i % 9;
  // Angles in degrees from the bottom (90°) up each side to about 25° short of the top.
  const deg = 90 + side * (18 + k * 16);
  const a = (deg * Math.PI) / 180;
  const x = 100 + Math.cos(a) * 58;
  const y = 100 + Math.sin(a) * 58;
  return { x, y, rot: deg + 90 + side * 28 };
});

/**
 * A struck medallion: gilt disc, beaded rim, a legend round the edge, a laurel
 * wreath and an emblem in the field. `legend` is decorative lettering; pass a
 * translated string.
 */
export function Medallion({
  emblem = 'hexagon',
  legend,
  className = '',
  strike = false,
}: {
  emblem?: EmblemKind;
  legend: string;
  className?: string;
  strike?: boolean;
}) {
  const ring = `rc-ring-${useId().replace(/[^a-zA-Z0-9_-]/g, '')}`;
  return (
    <svg
      className={`medallion ${className}`.trim()}
      viewBox="0 0 200 200"
      aria-hidden="true"
      focusable="false"
      {...(strike ? { 'data-strike': '' } : {})}
    >
      <defs>
        <path id={ring} d="M100 100m-73 0a73 73 0 1 1 146 0a73 73 0 1 1-146 0" />
      </defs>
      <circle cx="100" cy="100" r="98" fill="url(#rc-gold-r)" />
      <circle cx="100" cy="100" r="96" fill="none" stroke="#5f3f12" strokeWidth="1.2" />
      <g fill="#f6e3a1" opacity="0.9">
        {BEADS.map(([x, y], i) => (
          <circle key={i} cx={x.toFixed(2)} cy={y.toFixed(2)} r="2.1" />
        ))}
      </g>
      <circle cx="100" cy="100" r="85" fill="url(#rc-gold-field)" stroke="#6e4b17" strokeWidth="1.4" />
      <circle cx="100" cy="100" r="64" fill="none" stroke="#6e4b17" strokeWidth="0.9" opacity="0.8" />
      <text className="medallion-legend" fill="#4a300c">
        <textPath href={`#${ring}`} startOffset="50%" textAnchor="middle">
          {legend}
        </textPath>
      </text>
      <g fill="#7c5719" opacity="0.85">
        {LEAVES.map((l, i) => (
          <ellipse
            key={i}
            cx={l.x.toFixed(2)}
            cy={l.y.toFixed(2)}
            rx="7.5"
            ry="2.8"
            transform={`rotate(${l.rot.toFixed(1)} ${l.x.toFixed(2)} ${l.y.toFixed(2)})`}
          />
        ))}
      </g>
      <g
        transform="translate(62 62) scale(0.76)"
        fill="none"
        stroke="#3d2708"
        strokeWidth="3.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d={EMBLEM_PATHS[emblem]} />
      </g>
    </svg>
  );
}

/* ── frames ──────────────────────────────────────────────────────────────── */

/** One filigree corner (top-start); the frame mirrors it into the other three. */
export function Corner({ className = '' }: { className?: string }) {
  return (
    <svg
      className={`corner ${className}`.trim()}
      viewBox="0 0 80 80"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      aria-hidden="true"
      focusable="false"
    >
      <path d="M22 10C40 2 58 2 66 12c6 8-2 16-10 12-6-3-4-10 2-10M10 22C2 40 2 58 12 66c8 6 16-2 12-10-3-6-10-4-10 2M26 14c6 4 12 4 18 0M14 26c4 6 4 12 0 18M30 9c3-3 7-4 11-3M9 30c-3 3-4 7-3 11" />
      <circle cx="14" cy="14" r="5" />
      <path d="M14 5v4M14 19v4M5 14h4M19 14h4M8 8l3 3M17 17l3 3M20 8l-3 3M8 20l3-3" strokeWidth="1.1" />
    </svg>
  );
}

/**
 * A gilded frame: layered gilt rules in CSS (`.gframe`) and four filigree
 * corners. `tone` picks the ground inside: `porphyry` (dark) or `marble` (light).
 */
export function Frame({
  children,
  className = '',
  tone = 'porphyry',
  draw = false,
  as: Tag = 'div',
  id,
}: {
  children: ReactNode;
  className?: string;
  tone?: 'porphyry' | 'marble';
  draw?: boolean;
  as?: 'div' | 'section' | 'article' | 'figure' | 'aside';
  id?: string;
}) {
  return (
    <Tag className={`gframe gframe--${tone} ${className}`.trim()} id={id}>
      <span className="gframe-corners" aria-hidden="true" {...(draw ? { 'data-draw': '' } : {})}>
        <Corner className="c-ts" />
        <Corner className="c-te" />
        <Corner className="c-bs" />
        <Corner className="c-be" />
      </span>
      {children}
    </Tag>
  );
}

/** A horizontal acanthus rule: gilt hairlines either side of a rosette and two scrolls. */
export function AcanthusRule({ className = '' }: { className?: string }) {
  return (
    <div className={`acanthus ${className}`.trim()} aria-hidden="true" data-draw="">
      <span className="acanthus-line" data-rule="" />
      <svg
        viewBox="0 0 240 48"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
        focusable="false"
      >
        <g>
          <path d="M130 24c20 0 30-14 48-12 14 2 16 18 4 20-8 1-10-8-3-10M140 24c10 10 26 12 36 6M182 32c18 4 32-6 50-8M150 18c6-8 14-10 20-8" />
        </g>
        <g transform="translate(240 0) scale(-1 1)">
          <path d="M130 24c20 0 30-14 48-12 14 2 16 18 4 20-8 1-10-8-3-10M140 24c10 10 26 12 36 6M182 32c18 4 32-6 50-8M150 18c6-8 14-10 20-8" />
        </g>
        <circle cx="120" cy="24" r="6" />
        <circle cx="120" cy="24" r="2" fill="currentColor" />
        <path d="M120 12v5M120 31v5M108 24h5M127 24h5M112 16l3 3M125 29l3 3M128 16l-3 3M112 32l3-3" strokeWidth="1.1" />
      </svg>
      <span className="acanthus-line" data-rule="" />
    </div>
  );
}

/** A coffered ceiling: the shared coffer pattern filling the box. */
export function Coffers({ className = '' }: { className?: string }) {
  return (
    <svg className={`coffers ${className}`.trim()} aria-hidden="true" focusable="false" preserveAspectRatio="none">
      <rect width="100%" height="100%" fill="url(#rc-coffer)" />
    </svg>
  );
}

/** A small gilt rosette, for list bullets and section marks. */
export function Rosette({ className = '' }: { className?: string }) {
  return (
    <svg className={`rosette ${className}`.trim()} viewBox="-20 -20 40 40" aria-hidden="true" focusable="false">
      <g fill="url(#rc-gold)">
        {PETALS_8.map((r) => (
          <ellipse key={r} rx="4" ry="11" transform={`rotate(${r}) translate(0 -8)`} />
        ))}
      </g>
      <circle r="5" fill="#f3dc93" stroke="#6e4b17" strokeWidth="1" />
    </svg>
  );
}

/** Roman numerals for ordinals in the Palazzo's inscriptions (1 to 39 is all the site needs). */
export function roman(n: number): string {
  const tens = ['', 'X', 'XX', 'XXX'][Math.floor(n / 10)] ?? '';
  const ones = ['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'][n % 10] ?? '';
  return tens + ones;
}
