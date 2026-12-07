/**
 * The Wunderkammer's ornament, drawn as inline SVG so it scales, prints and animates: the astrolabe that frames the
 * brain plates, filigree corners and frames for the vellum plates, rosettes, gilt rules, cartouches and illuminated
 * initials. Every stroke that should draw itself in carries `data-draw`; motion/useOrnament.ts animates them. All of
 * it is decorative (`aria-hidden`), so nothing here carries text a reader needs.
 *
 * The geometry is computed, not hand-traced: ticks, petals and almucantar circles come from loops, so the server and
 * the browser produce the same markup.
 */
import { useId } from 'react';
import type { ReactNode } from 'react';

const f = (n: number) => Number(n.toFixed(2));

/** Shared gilt gradients; render once per SVG that uses `url(#…)`, with an id prefix. */
function GiltDefs({ id }: { id: string }) {
  return (
    <defs>
      <linearGradient id={`${id}-gilt`} x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stopColor="#f6e3a1" />
        <stop offset="0.35" stopColor="#c9a24a" />
        <stop offset="0.6" stopColor="#8a6a22" />
        <stop offset="0.82" stopColor="#e9cf7d" />
        <stop offset="1" stopColor="#9c7a2c" />
      </linearGradient>
      <radialGradient id={`${id}-lapis`} cx="0.5" cy="0.45" r="0.6">
        <stop offset="0" stopColor="#1c3279" />
        <stop offset="0.7" stopColor="#0d1a46" />
        <stop offset="1" stopColor="#070d24" />
      </radialGradient>
    </defs>
  );
}

/** Tick marks around a circle: a long tick every `major`, a short one every `step` degrees. */
function ticks(cx: number, cy: number, r: number, step: number, major: number, long: number, short: number): string {
  let d = '';
  for (let a = 0; a < 360; a += step) {
    const len = a % major === 0 ? long : short;
    const rad = (a * Math.PI) / 180;
    const c = Math.cos(rad);
    const s = Math.sin(rad);
    d += `M${f(cx + r * c)} ${f(cy + r * s)}L${f(cx + (r - len) * c)} ${f(cy + (r - len) * s)}`;
  }
  return d;
}

/** One petal of a rosette: a pointed ellipse from the centre outwards, rotated. */
function petals(cx: number, cy: number, n: number, inner: number, outer: number, width: number): string {
  let d = '';
  for (let k = 0; k < n; k++) {
    const a = (k / n) * Math.PI * 2;
    const c = Math.cos(a);
    const s = Math.sin(a);
    const px = -s;
    const py = c;
    const x0 = cx + inner * c;
    const y0 = cy + inner * s;
    const x1 = cx + outer * c;
    const y1 = cy + outer * s;
    const mx = cx + ((inner + outer) / 2) * c;
    const my = cy + ((inner + outer) / 2) * s;
    d += `M${f(x0)} ${f(y0)}Q${f(mx + px * width)} ${f(my + py * width)} ${f(x1)} ${f(y1)}Q${f(mx - px * width)} ${f(my - py * width)} ${f(x0)} ${f(y0)}Z`;
  }
  return d;
}

export interface AstrolabeLabel {
  id: string;
  label: string;
}

/**
 * The astrolabe that holds the brain plates. `labels` are written around the limb (the eight regions of the tour);
 * the alidade (`.dl-alidade`) is the rule the tour turns to point at the plate being shown. The centre is left open
 * for the brain canvas and its poster.
 */
export function Astrolabe({ labels = [], className = '' }: { labels?: readonly AstrolabeLabel[]; className?: string }) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, '');
  const c = 500;
  const almucantars = [0.18, 0.34, 0.5, 0.66, 0.82].map((k) => ({ cy: c - 60 * k, r: 120 + 230 * k }));
  return (
    <svg className={`dl-astrolabe ${className}`.trim()} viewBox="0 0 1000 1000" aria-hidden="true" focusable="false">
      <GiltDefs id={uid} />
      <defs>
        <path id={`${uid}-limb`} d={`M${c} ${c - 438}a438 438 0 1 1 -0.01 0`} />
      </defs>
      <g className="dl-astro-limb" fill="none" stroke={`url(#${uid}-gilt)`}>
        <circle data-draw cx={c} cy={c} r="492" strokeWidth="6" />
        <circle data-draw cx={c} cy={c} r="478" strokeWidth="1.5" />
        <path d={ticks(c, c, 476, 2, 10, 22, 9)} strokeWidth="1.4" />
        <circle data-draw cx={c} cy={c} r="452" strokeWidth="1.5" />
        <circle data-draw cx={c} cy={c} r="420" strokeWidth="3" />
        <path d={ticks(c, c, 418, 15, 45, 14, 7)} strokeWidth="2" />
      </g>
      {labels.length ? (
        <text className="dl-astro-labels" fill="currentColor">
          {labels.map((l, i) => (
            <textPath
              key={l.id}
              href={`#${uid}-limb`}
              startOffset={`${((i + 0.5) / labels.length) * 100}%`}
              textAnchor="middle"
              data-region={l.id}
            >
              {l.label}
            </textPath>
          ))}
        </text>
      ) : null}
      <g className="dl-astro-rete" fill="none" stroke={`url(#${uid}-gilt)`} strokeWidth="1.6">
        {almucantars.map((a, i) => (
          <circle data-draw key={i} cx={c} cy={f(a.cy)} r={f(a.r)} opacity={0.35 + i * 0.1} />
        ))}
        <circle data-draw cx={c + 70} cy={c - 40} r="300" strokeWidth="2.4" strokeDasharray="2 10" />
        <path data-draw d={`M${c - 400} ${c}H${c + 400}M${c} ${c - 400}V${c + 400}`} strokeWidth="1" opacity="0.5" />
        <path d={petals(c, c, 16, 18, 64, 10)} strokeWidth="1.2" />
        <circle cx={c} cy={c} r="12" fill={`url(#${uid}-gilt)`} />
      </g>
      <g className="dl-alidade" style={{ transformOrigin: '500px 500px' }}>
        <path
          d={`M${c} ${c - 470}L${c - 10} ${c - 380}L${c - 4} ${c}L${c + 4} ${c}L${c + 10} ${c - 380}Z`}
          fill={`url(#${uid}-gilt)`}
          opacity="0.9"
        />
        <path d={`M${c} ${c + 470}L${c - 6} ${c + 400}L${c} ${c}L${c + 6} ${c + 400}Z`} fill={`url(#${uid}-gilt)`} opacity="0.5" />
        <circle cx={c} cy={c - 450} r="7" fill="#a3162b" stroke="#f1d98a" strokeWidth="2" />
      </g>
    </svg>
  );
}

/** An acanthus-and-volute corner. Placed four times by `PlateFrame`, mirrored by CSS. */
export function Filigree({ className = '' }: { className?: string }) {
  return (
    <svg className={`dl-filigree ${className}`.trim()} viewBox="0 0 140 140" aria-hidden="true" focusable="false">
      <g fill="none" stroke="currentColor" strokeLinecap="round">
        <path data-draw strokeWidth="2.4" d="M6 134 C6 70 22 30 64 14 C88 5 112 8 134 6" />
        <path data-draw strokeWidth="1.2" d="M14 134 C14 76 30 40 68 24 C92 14 114 16 134 14" />
        <path data-draw strokeWidth="1.6" d="M34 104 C14 86 22 52 50 54 C72 56 72 84 52 84 C38 84 38 68 50 68" />
        <path data-draw strokeWidth="1.6" d="M104 34 C86 14 52 22 54 50 C56 72 84 72 84 52 C84 38 68 38 68 50" />
        <path data-draw strokeWidth="1.2" d="M64 14 C70 28 64 40 50 46 M30 64 C42 64 48 58 50 46" />
        <path strokeWidth="1" d="M22 118 C30 110 40 108 48 112 M118 22 C110 30 108 40 112 48" />
        <circle cx="50" cy="50" r="4" fill="currentColor" stroke="none" />
        <circle cx="6" cy="134" r="3" fill="currentColor" stroke="none" />
        <circle cx="134" cy="6" r="3" fill="currentColor" stroke="none" />
      </g>
    </svg>
  );
}

/** A sixteen-petal rosette with a beaded ring. */
export function Rosette({ className = '', petalsCount = 16 }: { className?: string; petalsCount?: number }) {
  const beads = Array.from({ length: 24 }, (_, i) => {
    const a = (i / 24) * Math.PI * 2;
    return { x: f(50 + 44 * Math.cos(a)), y: f(50 + 44 * Math.sin(a)) };
  });
  return (
    <svg className={`dl-rosette ${className}`.trim()} viewBox="0 0 100 100" aria-hidden="true" focusable="false">
      <g fill="none" stroke="currentColor">
        <path data-draw d={petals(50, 50, petalsCount, 6, 38, 6)} strokeWidth="1.1" />
        <path d={petals(50, 50, petalsCount / 2, 4, 22, 4)} strokeWidth="0.9" transform="rotate(11.25 50 50)" />
        <circle data-draw cx="50" cy="50" r="40" strokeWidth="1" />
      </g>
      <g fill="currentColor">
        {beads.map((b, i) => (
          <circle key={i} cx={b.x} cy={b.y} r="1.5" />
        ))}
        <circle cx="50" cy="50" r="4" />
      </g>
    </svg>
  );
}

/** A horizontal gilt rule: tapering lines, beading and a rosette at its centre. */
export function GiltRule({ className = '' }: { className?: string }) {
  return (
    <div className={`dl-giltrule ${className}`.trim()} aria-hidden="true">
      <svg viewBox="0 0 600 24" preserveAspectRatio="none" focusable="false">
        <g fill="none" stroke="currentColor">
          <path data-draw d="M0 12 C120 12 200 6 270 12" strokeWidth="1.2" />
          <path data-draw d="M600 12 C480 12 400 6 330 12" strokeWidth="1.2" />
          <path d="M20 16 C140 16 210 13 272 16 M580 16 C460 16 390 13 328 16" strokeWidth="0.6" />
        </g>
      </svg>
      <Rosette className="dl-giltrule-rosette" petalsCount={12} />
    </div>
  );
}

/**
 * The engraved frame of a plate: a double gilt border, a hairline inset, and filigree in all four corners. The frame
 * is the plate's border, never under its text.
 */
export function PlateFrame({
  children,
  className = '',
  as: Tag = 'div',
  tone = 'vellum',
  id,
  labelledBy,
}: {
  children: ReactNode;
  className?: string;
  as?: 'div' | 'section' | 'article' | 'aside' | 'li';
  tone?: 'vellum' | 'lapis';
  id?: string;
  labelledBy?: string;
}) {
  return (
    <Tag className={`dl-plate dl-plate-${tone} ${className}`.trim()} id={id} aria-labelledby={labelledBy}>
      <span className="dl-plate-corner dl-c-ss" aria-hidden="true">
        <Filigree />
      </span>
      <span className="dl-plate-corner dl-c-se" aria-hidden="true">
        <Filigree />
      </span>
      <span className="dl-plate-corner dl-c-es" aria-hidden="true">
        <Filigree />
      </span>
      <span className="dl-plate-corner dl-c-ee" aria-hidden="true">
        <Filigree />
      </span>
      <div className="dl-plate-body">{children}</div>
    </Tag>
  );
}

/** A cartouche: a section title in a scrolled frame, with a small-capitals label over it. */
export function Cartouche({
  label,
  children,
  as: Tag = 'h2',
  id,
}: {
  label?: string;
  children: ReactNode;
  as?: 'h1' | 'h2' | 'h3';
  id?: string;
}) {
  return (
    <div className="dl-cartouche">
      <svg className="dl-cartouche-scroll dl-cs-start" viewBox="0 0 60 80" aria-hidden="true" focusable="false">
        <path data-draw d="M58 6 C30 6 8 18 8 40 C8 62 30 74 58 74 M58 18 C38 18 22 26 22 40 C22 54 38 62 58 62 M30 40 a8 8 0 1 1 16 0 a8 8 0 1 1 -16 0" fill="none" stroke="currentColor" strokeWidth="1.6" />
      </svg>
      <div className="dl-cartouche-text">
        {label ? <span className="dl-sc dl-cartouche-label">{label}</span> : null}
        <Tag id={id} className="dl-cartouche-title">
          {children}
        </Tag>
      </div>
      <svg className="dl-cartouche-scroll dl-cs-end" viewBox="0 0 60 80" aria-hidden="true" focusable="false">
        <path data-draw d="M2 6 C30 6 52 18 52 40 C52 62 30 74 2 74 M2 18 C22 18 38 26 38 40 C38 54 22 62 2 62 M14 40 a8 8 0 1 1 16 0 a8 8 0 1 1 -16 0" fill="none" stroke="currentColor" strokeWidth="1.6" />
      </svg>
    </div>
  );
}

/**
 * An illuminated initial: the first letter of a paragraph in carmine inside a gilt frame with a vine. The letter is
 * hidden from assistive technology because the paragraph keeps its full text (`rest` is the text after the letter,
 * and the whole word is read from a visually hidden copy).
 */
export function Illuminated({ text, className = '' }: { text: string; className?: string }) {
  const first = text.slice(0, 1);
  const rest = text.slice(1);
  return (
    <p className={`dl-illuminated ${className}`.trim()}>
      <span className="dl-initial" aria-hidden="true">
        <svg viewBox="0 0 100 100" focusable="false">
          <rect x="3" y="3" width="94" height="94" fill="none" stroke="currentColor" strokeWidth="3" />
          <rect x="9" y="9" width="82" height="82" fill="none" stroke="currentColor" strokeWidth="1" />
          <path
            data-draw
            d="M9 91 C20 70 14 56 30 50 C40 46 38 34 28 30 M91 9 C80 30 86 44 70 50 C60 54 62 66 72 70"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.3"
          />
          <circle cx="28" cy="30" r="3" fill="currentColor" />
          <circle cx="72" cy="70" r="3" fill="currentColor" />
        </svg>
        <span className="dl-initial-letter">{first}</span>
      </span>
      <span className="dl-sr">{first}</span>
      {rest}
    </p>
  );
}

/** Roman numerals for plate numbers (1–39 is all the site needs). */
export function roman(n: number): string {
  const table: [number, string][] = [
    [10, 'X'],
    [9, 'IX'],
    [5, 'V'],
    [4, 'IV'],
    [1, 'I'],
  ];
  let out = '';
  let v = n;
  for (const [k, s] of table) {
    while (v >= k) {
      out += s;
      v -= k;
    }
  }
  return out;
}
