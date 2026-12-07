/**
 * RMH Elections ornament: the "Rococo republic" drawn as inline SVG and CSS,
 * never clip-art. Gilt rocaille corners and civic cartouches frame content,
 * cockade rosettes and an escutcheon carry the brand, laurel wreaths crown the
 * numbers that matter, festoon swags hang over each page head, filigree rules
 * divide sections. Every piece is decorative (`aria-hidden`) and sits around
 * content, never under body text.
 *
 * The gilt is one set of gradients (`GiltDefs`, rendered once by the layout)
 * that every ornament references by id. `data-el-draw` / `data-el-spin` hook the
 * stroke-draw and turn-in entrances in `motion/useStage.ts`.
 *
 * Coordinates computed here are rounded to two decimals so server and client
 * produce byte-identical markup.
 */
import type { ElementType, ReactNode } from 'react';

const r2 = (n: number) => Math.round(n * 100) / 100;

/** The shared gradients. Rendered once, zero-size, by the layout. */
export function GiltDefs() {
  return (
    <svg width="0" height="0" style={{ position: 'absolute' }} aria-hidden focusable="false">
      <defs>
        <linearGradient id="el-gilt" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#6e5212" />
          <stop offset="0.28" stopColor="#c99b3a" />
          <stop offset="0.5" stopColor="#f3dc93" />
          <stop offset="0.72" stopColor="#b8892b" />
          <stop offset="1" stopColor="#7a5a14" />
        </linearGradient>
        <linearGradient id="el-gilt-v" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#f6e2a0" />
          <stop offset="0.45" stopColor="#c3953a" />
          <stop offset="1" stopColor="#6e5212" />
        </linearGradient>
        <radialGradient id="el-boss" cx="0.38" cy="0.32" r="0.75">
          <stop offset="0" stopColor="#fff4cf" />
          <stop offset="0.4" stopColor="#d9b257" />
          <stop offset="1" stopColor="#6e5212" />
        </radialGradient>
        <clipPath id="el-shield-clip">
          <path d="M10 6 H90 V46 C90 76 66 92 50 102 C34 92 10 76 10 46 Z" />
        </clipPath>
        <linearGradient id="el-plum" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#7a3b68" />
          <stop offset="1" stopColor="#3f1b36" />
        </linearGradient>
      </defs>
    </svg>
  );
}

/** A gilt rocaille corner: a C-scroll with curled ends, an acanthus leaf and a shell in the angle. */
export function RocailleCorner({ className = '' }: { className?: string }) {
  return (
    <svg className={`el-corner ${className}`.trim()} viewBox="0 0 80 80" aria-hidden focusable="false" data-el-draw>
      <g fill="none" stroke="url(#el-gilt)" strokeLinecap="round" strokeWidth="2.2">
        <path d="M5 76 C5 38 22 13 62 6 c8 -1.5 13 3.5 11.5 9 c-1.6 4.6 -8 4.8 -9.2 1 c-.8 -2.6 1.6 -4.4 3.6 -3.4" />
        <path d="M5 76 c-1.6 -7.8 3.6 -13.4 9.6 -11.6 c4.6 1.6 4.8 8 1 9.2 c-2.6 .8 -4.4 -1.6 -3.4 -3.6" />
        <path d="M13 69 C15 42 29 21 56 15" strokeWidth="1.2" opacity="0.8" />
        <path d="M19 44 c5 -5 12 -4 14 2 c-5 -1 -9 1 -11 5 M28 28 c4 -6 12 -7 16 -2 c-5 0 -9 2 -10 6" strokeWidth="1.4" />
        <path d="M5 5 l19 4 M5 5 l15 11 M5 5 l11 15 M5 5 l4 19 M24 9 Q23 22 9 24" strokeWidth="1.3" />
        <circle cx="5" cy="5" r="2.6" fill="url(#el-boss)" stroke="none" />
      </g>
    </svg>
  );
}

/**
 * A civic cartouche: layered gilt rules with a rocaille corner in each angle and
 * an optional crest (rosette, escutcheon, laurel) set on the top edge.
 * `tone="salon"` is the night-blue panel with ivory text.
 */
export function Cartouche({
  as: Tag = 'div',
  children,
  className = '',
  crest,
  tone = 'vellum',
  id,
  label,
}: {
  as?: ElementType;
  children: ReactNode;
  className?: string;
  crest?: ReactNode;
  tone?: 'vellum' | 'salon' | 'ivory';
  id?: string;
  label?: string;
}) {
  return (
    <Tag className={`el-cart el-cart--${tone} ${className}`.trim()} id={id} aria-label={label}>
      <RocailleCorner className="el-corner--ss" />
      <RocailleCorner className="el-corner--se" />
      <RocailleCorner className="el-corner--es" />
      <RocailleCorner className="el-corner--ee" />
      {crest ? (
        <span className="el-cart__crest" aria-hidden>
          {crest}
        </span>
      ) : null}
      <div className="el-cart__in">{children}</div>
    </Tag>
  );
}

/** A tricolour-free cockade: pleated gilt, ivory and plum rings around a gilt boss. */
export function Rosette({ size = 64, className = '', spin = false }: { size?: number; className?: string; spin?: boolean }) {
  const outer = Array.from({ length: 24 }, (_, i) => i * 15);
  const inner = Array.from({ length: 16 }, (_, i) => i * 22.5);
  return (
    <svg
      className={`el-rosette ${className}`.trim()}
      width={size}
      height={size}
      viewBox="-50 -50 100 100"
      aria-hidden
      focusable="false"
      {...(spin ? { 'data-el-spin': '' } : {})}
    >
      <g>
        {outer.map((a) => (
          <path key={a} d="M0 -48 L7 -30 L-7 -30 Z" transform={`rotate(${a})`} fill="url(#el-gilt-v)" stroke="#6e5212" strokeWidth="0.6" />
        ))}
        <circle r="31" fill="#f8f1df" stroke="url(#el-gilt)" strokeWidth="2" />
        {inner.map((a) => (
          <path key={a} d="M0 -29 L5 -16 L-5 -16 Z" transform={`rotate(${a})`} fill="url(#el-plum)" />
        ))}
        <circle r="16" fill="url(#el-plum)" stroke="url(#el-gilt)" strokeWidth="1.6" />
        <circle r="9" fill="url(#el-boss)" />
      </g>
    </svg>
  );
}

function starPath(cx: number, cy: number, R: number, r: number): string {
  const pts: string[] = [];
  for (let i = 0; i < 10; i++) {
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    const rad = i % 2 === 0 ? R : r;
    pts.push(`${r2(cx + rad * Math.cos(a))} ${r2(cy + rad * Math.sin(a))}`);
  }
  return `M${pts.join(' L')} Z`;
}

/** The brand escutcheon: a gilt-edged shield, three stars on a plum chief, ivory and plum pales below. */
export function Escutcheon({ className = '', size = 40 }: { className?: string; size?: number }) {
  return (
    <svg className={`el-escutcheon ${className}`.trim()} width={size} height={size * 1.08} viewBox="0 0 100 108" aria-hidden focusable="false">
      <g clipPath="url(#el-shield-clip)">
        <rect x="0" y="0" width="100" height="108" fill="#f8f1df" />
        {[22, 42, 62, 82].map((x) => (
          <rect key={x} x={x - 6} y="34" width="11" height="74" fill="#5c2a4f" />
        ))}
        <rect x="0" y="0" width="100" height="34" fill="url(#el-plum)" />
        {[30, 50, 70].map((x) => (
          <path key={x} d={starPath(x, 19, 8, 3.4)} fill="url(#el-boss)" />
        ))}
      </g>
      <path d="M10 6 H90 V46 C90 76 66 92 50 102 C34 92 10 76 10 46 Z" fill="none" stroke="url(#el-gilt)" strokeWidth="5" />
    </svg>
  );
}

/** A laurel wreath: two leafy branches meeting under the figure they crown. */
export function Laurel({ className = '' }: { className?: string }) {
  const leaves = Array.from({ length: 9 }, (_, i) => {
    const a = Math.PI * (0.62 + i * 0.085);
    return { x: r2(60 + 50 * Math.cos(a)), y: r2(56 + 50 * Math.sin(a)), rot: r2((a * 180) / Math.PI + 90) };
  });
  return (
    <svg className={`el-laurel ${className}`.trim()} viewBox="0 0 120 112" aria-hidden focusable="false">
      <g fill="url(#el-gilt-v)" stroke="#6e5212" strokeWidth="0.5">
        {leaves.map((l, i) => (
          <ellipse key={`l${i}`} cx={l.x} cy={l.y} rx="5" ry="11" transform={`rotate(${l.rot} ${l.x} ${l.y})`} />
        ))}
        {leaves.map((l, i) => (
          <ellipse key={`r${i}`} cx={r2(120 - l.x)} cy={l.y} rx="5" ry="11" transform={`rotate(${r2(-l.rot)} ${r2(120 - l.x)} ${l.y})`} />
        ))}
      </g>
      <path d="M44 104 Q60 96 76 104" fill="none" stroke="url(#el-gilt)" strokeWidth="3" strokeLinecap="round" />
    </svg>
  );
}

/** A festoon: three gilt swags with tassels, hung across the top of a page head. */
export function Swag({ className = '' }: { className?: string }) {
  return (
    <svg className={`el-swag ${className}`.trim()} viewBox="0 0 1200 90" preserveAspectRatio="none" aria-hidden focusable="false" data-el-draw>
      <g fill="none" stroke="url(#el-gilt)" strokeLinecap="round" vectorEffect="non-scaling-stroke">
        <path d="M0 8 Q200 86 400 8 Q600 86 800 8 Q1000 86 1200 8" strokeWidth="3" vectorEffect="non-scaling-stroke" />
        <path d="M0 4 Q200 70 400 4 Q600 70 800 4 Q1000 70 1200 4" strokeWidth="1.4" opacity="0.7" vectorEffect="non-scaling-stroke" />
        <path d="M400 8 V40 M800 8 V40" strokeWidth="2" vectorEffect="non-scaling-stroke" />
      </g>
    </svg>
  );
}

/** A filigree rule: mirrored acanthus scrolls running out of a central rosette. */
export function Filigree({ className = '' }: { className?: string }) {
  const half = 'M188 16 C172 2 152 2 144 14 C136 26 118 26 112 16 C106 6 90 6 84 16 C78 24 62 24 56 16 S30 8 6 16';
  const leaves = 'M144 14 c-6 -8 -16 -8 -20 -2 M112 16 c4 -7 12 -9 16 -5 M84 16 c-5 -6 -12 -6 -15 -1';
  return (
    <svg className={`el-filigree ${className}`.trim()} viewBox="0 0 400 32" aria-hidden focusable="false" data-el-draw>
      <g fill="none" stroke="url(#el-gilt)" strokeWidth="1.8" strokeLinecap="round">
        <path d={half} />
        <path d={leaves} strokeWidth="1.2" />
        <g transform="translate(400 0) scale(-1 1)">
          <path d={half} />
          <path d={leaves} strokeWidth="1.2" />
        </g>
        <circle cx="200" cy="16" r="8" />
        <circle cx="200" cy="16" r="3.4" fill="url(#el-boss)" stroke="none" />
      </g>
    </svg>
  );
}

/** A heading set on a forked ribbon banner (the ribbon is the heading's own ground, high contrast). */
export function Ribbon({ as: Tag = 'p', children, className = '', id }: { as?: ElementType; children: ReactNode; className?: string; id?: string }) {
  return (
    <Tag className={`el-ribbon ${className}`.trim()} id={id} data-el-unfurl="">
      <span className="el-ribbon__band">{children}</span>
    </Tag>
  );
}
