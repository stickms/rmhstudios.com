/**
 * RMH Fashion's ornament vocabulary — rococo couture, drawn as inline SVG.
 *
 * Every shape here is drawn, not pasted: gilt strokes (`.orn-stroke`) that `FashionPage` traces in with a
 * stroke-dash animation, and gilded fills (`.orn-fill`) that bloom after them. The gradients live once in
 * `<OrnamentDefs>` (mounted by the layout) and are referenced by id, so a page of forty ornaments carries one
 * set of gradient definitions.
 *
 * The vocabulary, so no two sites share one:
 *   Rocaille   — the C-and-S scroll with a shell fan and an acanthus leaf: the corner of every gilt frame.
 *   GiltFrame  — a layered gilt frame (bead, fillet, ogee) with four rocailles; a mirror, a portrait, a plate.
 *   Cartouche  — an asymmetric rococo shield for numbers and titles.
 *   Bow        — a silk ribbon bow with tails: the section rule.
 *   Rosette    — a sixteen-petal rosette, as on the Hall of Mirrors' ceiling bosses.
 *   Scissors / Needle — the atelier's own marks.
 *   Initial    — an illuminated drop capital in Great Vibes inside a gilt square of filigree.
 *   LaceEdge   — a scalloped lace border with pinholes (pure CSS, `.lace`).
 *
 * All decorative: `aria-hidden`, never under body text.
 */
import type { ReactNode } from 'react';

/** The gilt gradients every ornament strokes and fills with. Mounted once, by the layout. */
export function OrnamentDefs() {
  return (
    <svg className="orn-defs" width="0" height="0" aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id="rmhf-gilt" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#8a6424" />
          <stop offset="0.28" stopColor="#e9cf86" />
          <stop offset="0.5" stopColor="#b88a3b" />
          <stop offset="0.72" stopColor="#f3dea0" />
          <stop offset="1" stopColor="#7a5519" />
        </linearGradient>
        <linearGradient id="rmhf-gilt-soft" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#f6e3a8" />
          <stop offset="0.55" stopColor="#c99a48" />
          <stop offset="1" stopColor="#8f6727" />
        </linearGradient>
        <radialGradient id="rmhf-pearl" cx="0.35" cy="0.35" r="0.7">
          <stop offset="0" stopColor="#fffaf3" />
          <stop offset="0.6" stopColor="#f1dfd9" />
          <stop offset="1" stopColor="#c9aeb0" />
        </radialGradient>
        <linearGradient id="rmhf-silk" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#e7aeb7" />
          <stop offset="0.5" stopColor="#f8dde1" />
          <stop offset="1" stopColor="#d48f9b" />
        </linearGradient>
      </defs>
    </svg>
  );
}

type Corner = 'tl' | 'tr' | 'bl' | 'br';

/**
 * The rocaille: a C-scroll sweeping along the corner, a counter S-scroll inside it, a shell fan at the corner
 * itself, an acanthus leaf and a string of pearls. Drawn for the top-left corner; the other three are mirrors.
 */
export function Rocaille({ corner = 'tl', className = '' }: { corner?: Corner; className?: string }) {
  return (
    <svg className={`orn rocaille rocaille-${corner} ${className}`.trim()} viewBox="0 0 120 120" aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rmhf-gilt)" strokeLinecap="round" strokeLinejoin="round">
        {/* the great C-scroll and its curls */}
        <path className="orn-stroke" strokeWidth="2.4" d="M5 116 C5 52 30 12 94 6" />
        <path className="orn-stroke" strokeWidth="1.6" d="M94 6 c11 -1 17 7 12 14 c-4 6 -13 4 -12 -3 c1 -4 5 -5 7 -3" />
        <path className="orn-stroke" strokeWidth="1.6" d="M5 116 c-2 -10 7 -16 13 -11 c5 4 1 12 -5 10 c-3 -1 -3 -5 0 -6" />
        {/* the inner S-scroll */}
        <path className="orn-stroke" strokeWidth="1.2" d="M15 110 C17 66 36 30 84 18" />
        <path className="orn-stroke" strokeWidth="1.1" d="M30 92 c6 -14 18 -20 30 -18 c-10 4 -14 12 -12 20 c-6 -6 -14 -6 -18 -2" />
        {/* shell fan in the corner */}
        <path className="orn-stroke" strokeWidth="1.3" d="M9 44 Q12 30 22 31 Q22 20 33 21 Q34 11 46 9" />
        <path className="orn-stroke" strokeWidth="0.9" d="M8 8 L22 31 M8 8 L33 21 M8 8 L16 38 M8 8 L40 14" />
        {/* acanthus leaf */}
        <path className="orn-stroke" strokeWidth="1" d="M44 64 C54 54 64 56 72 46 C66 54 56 52 52 42 C50 54 44 56 44 64 Z" />
        <path className="orn-stroke" strokeWidth="0.8" d="M60 40 c4 6 2 12 -4 15" />
      </g>
      <g className="orn-fill" fill="url(#rmhf-gilt-soft)">
        <path d="M44 64 C54 54 64 56 72 46 C66 54 56 52 52 42 C50 54 44 56 44 64 Z" opacity="0.55" />
        <circle cx="8" cy="8" r="3.2" />
      </g>
      <g className="orn-fill" fill="url(#rmhf-pearl)" stroke="#b9925a" strokeWidth="0.4">
        <circle cx="24" cy="58" r="2.2" />
        <circle cx="32" cy="46" r="2" />
        <circle cx="42" cy="36" r="1.8" />
        <circle cx="53" cy="28" r="1.6" />
        <circle cx="64" cy="22" r="1.4" />
      </g>
    </svg>
  );
}

/**
 * A layered gilt frame: an outer bead, a fillet, an ogee, the mat, and a rocaille in each corner. `tone` sets
 * the mat: `silk` (powdered pink), `celadon`, `mirror` (silvered glass with foxing) or `none`.
 */
export function GiltFrame({
  children,
  tone = 'silk',
  className = '',
  as: Tag = 'div',
  label,
}: {
  children: ReactNode;
  tone?: 'silk' | 'celadon' | 'mirror' | 'ivory' | 'none';
  className?: string;
  as?: 'div' | 'figure' | 'section' | 'article';
  /** A title set in a cartouche over the top rail. */
  label?: ReactNode;
}) {
  return (
    <Tag className={`gilt gilt-${tone} ${className}`.trim()}>
      <span className="gilt-bead" aria-hidden="true" />
      <Rocaille corner="tl" />
      <Rocaille corner="tr" />
      <Rocaille corner="bl" />
      <Rocaille corner="br" />
      {label ? <span className="gilt-label">{label}</span> : null}
      <div className="gilt-mat">{children}</div>
    </Tag>
  );
}

/** An asymmetric rococo cartouche with its content centred inside: a look's number, a step's numeral. */
export function Cartouche({ children, className = '' }: { children: ReactNode; className?: string }) {
  return (
    <span className={`cartouche ${className}`.trim()}>
      <svg className="orn cartouche-svg" viewBox="0 0 120 92" aria-hidden="true" focusable="false">
        <path
          className="orn-fill"
          fill="#fbf3ee"
          d="M60 6 C76 4 88 12 96 10 C106 8 112 18 106 26 C116 34 116 58 106 66 C112 76 104 86 94 82 C86 80 76 88 60 86 C44 88 34 80 26 82 C16 86 8 76 14 66 C4 58 4 34 14 26 C8 18 14 8 24 10 C32 12 44 4 60 6 Z"
        />
        <g fill="none" stroke="url(#rmhf-gilt)" strokeLinecap="round">
          <path
            className="orn-stroke"
            strokeWidth="2"
            d="M60 6 C76 4 88 12 96 10 C106 8 112 18 106 26 C116 34 116 58 106 66 C112 76 104 86 94 82 C86 80 76 88 60 86 C44 88 34 80 26 82 C16 86 8 76 14 66 C4 58 4 34 14 26 C8 18 14 8 24 10 C32 12 44 4 60 6 Z"
          />
          <path className="orn-stroke" strokeWidth="0.9" d="M60 13 C74 11 86 18 98 18 C102 30 104 62 98 74 C86 74 74 81 60 79 C46 81 34 74 22 74 C16 62 18 30 22 18 C34 18 46 11 60 13 Z" />
          <path className="orn-stroke" strokeWidth="1.2" d="M50 6 c4 -6 16 -6 20 0 M50 86 c4 6 16 6 20 0" />
        </g>
      </svg>
      <span className="cartouche-text">{children}</span>
    </span>
  );
}

/** A silk ribbon bow with long tails and gilt rules running out to either side: the site's section break. */
export function Bow({ className = '' }: { className?: string }) {
  return (
    <div className={`bow-rule ${className}`.trim()} aria-hidden="true">
      <svg className="orn bow" viewBox="0 0 160 64" focusable="false">
        <g fill="url(#rmhf-silk)" stroke="#b5737f" strokeWidth="0.8" className="orn-fill">
          <path d="M80 30 C66 14 44 8 38 18 C32 28 46 40 80 34 Z" />
          <path d="M80 30 C94 14 116 8 122 18 C128 28 114 40 80 34 Z" />
          <path d="M78 34 C70 44 62 54 56 62 L64 60 L66 66 C72 56 78 46 82 36 Z" />
          <path d="M82 34 C90 44 98 54 104 62 L96 60 L94 66 C88 56 82 46 78 36 Z" />
          <ellipse cx="80" cy="32" rx="6" ry="5" />
        </g>
        <g fill="none" stroke="url(#rmhf-gilt)" strokeLinecap="round">
          <path className="orn-stroke" strokeWidth="1" d="M46 20 C54 24 66 28 78 30 M114 20 C106 24 94 28 82 30" />
        </g>
      </svg>
    </div>
  );
}

/** A sixteen-petal rosette, as on a ceiling boss. */
export function Rosette({ className = '' }: { className?: string }) {
  const petals = Array.from({ length: 16 }, (_, i) => i * 22.5);
  return (
    <svg className={`orn rosette ${className}`.trim()} viewBox="-50 -50 100 100" aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rmhf-gilt)" strokeWidth="1.1">
        {petals.map((a) => (
          <path key={a} className="orn-stroke" transform={`rotate(${a})`} d="M0 -12 C6 -22 6 -36 0 -46 C-6 -36 -6 -22 0 -12 Z" />
        ))}
        <circle className="orn-stroke" r="11" />
        <circle className="orn-stroke" r="47" strokeWidth="0.7" />
      </g>
      <circle className="orn-fill" r="7" fill="url(#rmhf-gilt-soft)" />
    </svg>
  );
}

/** Tailor's shears, open: the atelier's mark. */
export function Shears({ className = '' }: { className?: string }) {
  return (
    <svg className={`orn shears ${className}`.trim()} viewBox="0 0 120 60" aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rmhf-gilt)" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
        <path className="orn-stroke" d="M50 30 L116 8 M50 30 L116 52" />
        <path className="orn-stroke" d="M50 30 C40 24 34 14 22 14 C10 14 6 26 14 32 C22 38 36 34 50 30" />
        <path className="orn-stroke" d="M50 30 C40 36 34 46 22 46 C10 46 6 34 14 28" />
        <path className="orn-stroke" strokeWidth="0.9" d="M18 22 c4 -3 10 -2 12 2 M18 38 c4 3 10 2 12 -2" />
      </g>
      <circle className="orn-fill" cx="50" cy="30" r="3.4" fill="url(#rmhf-gilt-soft)" />
    </svg>
  );
}

/** A threaded needle tracing a running stitch. */
export function Needle({ className = '' }: { className?: string }) {
  return (
    <svg className={`orn needle ${className}`.trim()} viewBox="0 0 240 40" aria-hidden="true" focusable="false">
      <g fill="none" strokeLinecap="round">
        <path className="orn-stroke" stroke="#c9727f" strokeWidth="1.2" strokeDasharray="6 5" d="M4 26 C40 6 70 34 110 20 C150 6 170 30 196 20" />
        <path className="orn-stroke" stroke="url(#rmhf-gilt)" strokeWidth="2" d="M196 20 L236 8" />
        <ellipse className="orn-stroke" cx="200" cy="18.8" rx="4" ry="1.6" stroke="url(#rmhf-gilt)" strokeWidth="1" transform="rotate(-17 200 18.8)" />
      </g>
    </svg>
  );
}

/** An illuminated drop capital: the letter in Great Vibes on a celadon ground inside a filigree square. */
export function Initial({ letter }: { letter: string }) {
  return (
    <span className="initial" aria-hidden="true">
      <svg className="orn initial-frame" viewBox="0 0 100 100" focusable="false">
        <rect className="orn-fill" x="6" y="6" width="88" height="88" fill="#dbe8df" />
        <g fill="none" stroke="url(#rmhf-gilt)" strokeLinecap="round">
          <rect className="orn-stroke" x="3" y="3" width="94" height="94" strokeWidth="2.2" />
          <rect className="orn-stroke" x="9" y="9" width="82" height="82" strokeWidth="0.8" />
          <path className="orn-stroke" strokeWidth="1" d="M9 30 C20 28 28 20 30 9 M91 30 C80 28 72 20 70 9 M9 70 C20 72 28 80 30 91 M91 70 C80 72 72 80 70 91" />
          <path className="orn-stroke" strokeWidth="0.8" d="M14 20 c4 0 6 -2 6 -6 M86 20 c-4 0 -6 -2 -6 -6 M14 80 c4 0 6 2 6 6 M86 80 c-4 0 -6 2 -6 6" />
        </g>
      </svg>
      <span className="initial-letter">{letter}</span>
    </span>
  );
}

/** The atelier's tape measure as a rule: centimetre ticks, every fifth long, numbered every ten. */
export function TapeRule({ className = '' }: { className?: string }) {
  const ticks = Array.from({ length: 61 }, (_, i) => i);
  return (
    <svg className={`orn tape ${className}`.trim()} viewBox="0 0 610 30" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <rect className="orn-fill" x="0" y="4" width="610" height="22" fill="#f3e2b8" />
      <g stroke="#7a5519" strokeWidth="1">
        {ticks.map((i) => (
          <line key={i} className="orn-stroke" x1={5 + i * 10} x2={5 + i * 10} y1="4" y2={i % 10 === 0 ? 20 : i % 5 === 0 ? 15 : 10} />
        ))}
      </g>
    </svg>
  );
}
