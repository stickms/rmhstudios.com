/**
 * The banquet's ornament, drawn as inline SVG: gilt frames with acanthus
 * corners, the lemon peel that ends every rule, rosettes, cartouches, pearls,
 * a candle, and the still life on the front page.
 *
 * Everything is decoration (`aria-hidden`) and none of it sits under body text.
 * Strokes that should draw themselves in carry `pathLength={1}` inside a
 * `data-rr-draw` group; `rebar-rutabaga.css` animates them once they enter
 * (motion/useReveals.ts). Gradients are shared and live once per page in
 * `OrnamentDefs`, so a frame costs a few paths, not a copy of every gradient.
 */
import type { CSSProperties, ReactNode } from 'react';
import { helixPaths, rosettePetals, spiralPath } from './ornament-math';

/* ── shared paint ──────────────────────────────────────────────────────── */

/** One copy of every gradient and filter the ornaments reference by id. Mounted by the layout. */
export function OrnamentDefs() {
  return (
    <svg className="rr-defs" aria-hidden="true" focusable="false" width="0" height="0">
      <defs>
        <linearGradient id="rr-gilt" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#f3dc93" />
          <stop offset="0.28" stopColor="#b8893a" />
          <stop offset="0.52" stopColor="#f7e3a3" />
          <stop offset="0.78" stopColor="#8a6224" />
          <stop offset="1" stopColor="#d9b866" />
        </linearGradient>
        <linearGradient id="rr-gilt-v" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#f7e3a3" />
          <stop offset="0.5" stopColor="#a87a30" />
          <stop offset="1" stopColor="#e4c676" />
        </linearGradient>
        <radialGradient id="rr-lemon" cx="0.38" cy="0.32" r="0.75">
          <stop offset="0" stopColor="#fff2a6" />
          <stop offset="0.45" stopColor="#f0c93c" />
          <stop offset="0.85" stopColor="#b5850f" />
          <stop offset="1" stopColor="#6e4c06" />
        </radialGradient>
        <linearGradient id="rr-peel" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#9c7208" />
          <stop offset="0.5" stopColor="#f2cf48" />
          <stop offset="1" stopColor="#9c7208" />
        </linearGradient>
        <radialGradient id="rr-pewter" cx="0.42" cy="0.3" r="0.8">
          <stop offset="0" stopColor="#e3e6e4" />
          <stop offset="0.35" stopColor="#9aa0a3" />
          <stop offset="0.75" stopColor="#4d5357" />
          <stop offset="1" stopColor="#1e2224" />
        </radialGradient>
        <linearGradient id="rr-pewter-rim" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#c9cdcc" />
          <stop offset="1" stopColor="#3c4245" />
        </linearGradient>
        <radialGradient id="rr-sheen" cx="0.34" cy="0.28" r="0.5">
          <stop offset="0" stopColor="#ffffff" stopOpacity="0.85" />
          <stop offset="0.4" stopColor="#ffffff" stopOpacity="0.18" />
          <stop offset="1" stopColor="#ffffff" stopOpacity="0" />
        </radialGradient>
        <radialGradient id="rr-shade" cx="0.5" cy="0.5" r="0.5">
          <stop offset="0.55" stopColor="#000000" stopOpacity="0" />
          <stop offset="1" stopColor="#000000" stopOpacity="0.62" />
        </radialGradient>
        <radialGradient id="rr-flame" cx="0.5" cy="0.7" r="0.6">
          <stop offset="0" stopColor="#fffbe8" />
          <stop offset="0.35" stopColor="#ffd27a" />
          <stop offset="0.8" stopColor="#ff8a2a" stopOpacity="0.85" />
          <stop offset="1" stopColor="#c2410c" stopOpacity="0" />
        </radialGradient>
        <radialGradient id="rr-glow" cx="0.5" cy="0.5" r="0.5">
          <stop offset="0" stopColor="#ffcf7a" stopOpacity="0.55" />
          <stop offset="0.4" stopColor="#ff9f3a" stopOpacity="0.16" />
          <stop offset="1" stopColor="#ff9f3a" stopOpacity="0" />
        </radialGradient>
        <linearGradient id="rr-claret" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#c0404b" />
          <stop offset="1" stopColor="#4a0d14" />
        </linearGradient>
        <linearGradient id="rr-wood" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#3a2a1d" />
          <stop offset="0.08" stopColor="#1c140e" />
          <stop offset="1" stopColor="#0b0807" />
        </linearGradient>
      </defs>
    </svg>
  );
}

/* ── the lemon-peel rule ───────────────────────────────────────────────── */

const CURL_L = spiralPath(300, 20, 13, 1.5, 1.35, { start: Math.PI, dir: 1 });
const CURL_R = spiralPath(300, 20, 13, 1.5, 1.35, { start: 0, dir: -1 });

/**
 * A rule that meets in the middle in two peel curls, with a lemon between them.
 * Draws itself in from the curls outward.
 */
export function PeelRule({ className = '' }: { className?: string }) {
  return (
    <svg
      className={`rr-peelrule ${className}`.trim()}
      viewBox="0 0 600 40"
      preserveAspectRatio="xMidYMid meet"
      aria-hidden="true"
      focusable="false"
      data-rr-draw=""
    >
      <g fill="none" stroke="url(#rr-gilt)" strokeLinecap="round">
        <path d="M8 20H262" strokeWidth="1" pathLength={1} />
        <path d="M24 25H250" strokeWidth="0.6" opacity="0.6" pathLength={1} />
        <path d="M338 20H592" strokeWidth="1" pathLength={1} />
        <path d="M350 25H576" strokeWidth="0.6" opacity="0.6" pathLength={1} />
        <path d={CURL_L} transform="translate(-26 0)" strokeWidth="1.4" pathLength={1} />
        <path d={CURL_R} transform="translate(26 0)" strokeWidth="1.4" pathLength={1} />
      </g>
      <ellipse className="rr-peelrule-lemon" cx="300" cy="20" rx="9" ry="7" fill="url(#rr-lemon)" />
    </svg>
  );
}

/* ── frames ────────────────────────────────────────────────────────────── */

/** One acanthus-and-scroll corner, drawn for the top-left; CSS mirrors it to the other three. */
function Corner() {
  return (
    <svg className="rr-corner" viewBox="0 0 120 120" aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rr-gilt)" strokeLinecap="round" strokeLinejoin="round">
        <path d="M3 117V3H117" strokeWidth="2.2" />
        <path d="M10 117V10H117" strokeWidth="0.9" />
        <path d={spiralPath(36, 36, 15, 2, 1.6, { start: Math.PI * 0.75, dir: 1, steps: 48 })} strokeWidth="1.6" />
        <path d="M18 92C30 84 34 70 26 60C20 52 30 44 38 50" strokeWidth="1.3" />
        <path d="M92 18C84 30 70 34 60 26C52 20 44 30 50 38" strokeWidth="1.3" />
        <path d="M18 92C14 100 16 108 22 112" strokeWidth="1" />
        <path d="M92 18C100 14 108 16 112 22" strokeWidth="1" />
        <path d="M24 70C34 72 40 66 40 58M70 24C72 34 66 40 58 40" strokeWidth="0.8" />
      </g>
      <circle cx="10" cy="10" r="4.2" fill="url(#rr-gilt)" />
      <circle cx="36" cy="36" r="2.6" fill="#f0d68a" />
    </svg>
  );
}

/**
 * A gilt frame: layered mouldings in CSS and an acanthus corner at each angle.
 * `as` sets the element (a `figure` for a plate, `section` for a panel).
 */
export function Frame({
  children,
  className = '',
  as: Tag = 'div',
  tone = 'gilt',
  style,
}: {
  children: ReactNode;
  className?: string;
  as?: 'div' | 'section' | 'figure' | 'article' | 'aside';
  tone?: 'gilt' | 'pewter';
  style?: CSSProperties;
}) {
  return (
    <Tag className={`rr-frame rr-frame-${tone} ${className}`.trim()} style={style}>
      <span className="rr-frame-corners" aria-hidden="true">
        <Corner />
        <Corner />
        <Corner />
        <Corner />
      </span>
      {children}
    </Tag>
  );
}

/* ── rosette, cartouche ────────────────────────────────────────────────── */

const PETALS_OUT = rosettePetals(50, 50, 14, 46, 12);
const PETALS_IN = rosettePetals(50, 50, 6, 26, 8, 0.6);

export function Rosette({ className = '' }: { className?: string }) {
  return (
    <svg className={`rr-rosette ${className}`.trim()} viewBox="0 0 100 100" aria-hidden="true" focusable="false" data-rr-draw="">
      <path d={PETALS_OUT} fill="none" stroke="url(#rr-gilt)" strokeWidth="1" pathLength={1} />
      <path d={PETALS_IN} fill="rgba(240,214,138,0.12)" stroke="url(#rr-gilt)" strokeWidth="0.8" pathLength={1} />
      <circle cx="50" cy="50" r="5" fill="url(#rr-lemon)" />
    </svg>
  );
}

const SCROLL = spiralPath(14, 14, 10, 1.2, 1.25, { start: -Math.PI / 2, dir: -1, steps: 40 });

/** A small label in a scrolled cartouche: the page's kicker above its title. */
export function Cartouche({ children, as: Tag = 'p' }: { children: ReactNode; as?: 'p' | 'span' }) {
  return (
    <Tag className="rr-cartouche">
      <svg className="rr-cartouche-end" viewBox="0 0 28 28" aria-hidden="true" focusable="false">
        <path d={SCROLL} fill="none" stroke="url(#rr-gilt)" strokeWidth="1.4" />
      </svg>
      <span className="rr-cartouche-text">{children}</span>
      <svg className="rr-cartouche-end rr-cartouche-end-b" viewBox="0 0 28 28" aria-hidden="true" focusable="false">
        <path d={SCROLL} fill="none" stroke="url(#rr-gilt)" strokeWidth="1.4" />
      </svg>
    </Tag>
  );
}

/* ── pearls ────────────────────────────────────────────────────────────── */

/** The dye of each course's sphere: the food's colour (the `--rebar-pearl-*` group in tokens-themes.css). */
export const PEARL_VAR: Record<string, string> = {
  'birch-caviar': 'var(--rebar-pearl-birch)',
  'rye-espuma': 'var(--rebar-pearl-rye)',
  'oyster-reverse': 'var(--rebar-pearl-oyster)',
  'rutabaga-400': 'var(--rebar-pearl-rutabaga)',
  'cod-nitro': 'var(--rebar-pearl-cod)',
  'marrow-pearls': 'var(--rebar-pearl-marrow)',
  'reindeer-smoke': 'var(--rebar-pearl-reindeer)',
  'cloudberry-frozen': 'var(--rebar-pearl-cloudberry)',
  gravel: 'var(--rebar-pearl-gravel)',
};

/** One sphere: the course's dye, a candle highlight and a shadowed limb. */
export function Pearl({ course, className = '', style }: { course: string; className?: string; style?: CSSProperties }) {
  return (
    <svg
      className={`rr-pearl ${className}`.trim()}
      viewBox="0 0 100 100"
      aria-hidden="true"
      focusable="false"
      style={{ ...style, ['--pearl' as string]: PEARL_VAR[course] ?? 'var(--rr-linen)' }}
    >
      <circle cx="50" cy="50" r="47" className="rr-pearl-body" />
      <circle cx="50" cy="50" r="47" fill="url(#rr-shade)" />
      <circle cx="50" cy="50" r="47" fill="url(#rr-sheen)" />
      <ellipse cx="36" cy="30" rx="9" ry="5" fill="#fff" opacity="0.7" transform="rotate(-30 36 30)" />
    </svg>
  );
}

/* ── candle ────────────────────────────────────────────────────────────── */

export function Candle({ className = '' }: { className?: string }) {
  return (
    <svg className={`rr-candle ${className}`.trim()} viewBox="0 0 60 160" aria-hidden="true" focusable="false">
      <circle className="rr-candle-glow" cx="30" cy="30" r="30" fill="url(#rr-glow)" />
      <path className="rr-candle-flame" d="M30 8C35 20 39 27 36 36C34 42 26 42 24 36C21 27 25 20 30 8Z" fill="url(#rr-flame)" />
      <path d="M30 36V44" stroke="#2a1d12" strokeWidth="1.5" />
      <rect x="20" y="44" width="20" height="78" rx="2" fill="#efe3c4" />
      <rect x="20" y="44" width="7" height="78" fill="#fffaf0" opacity="0.5" />
      <path d="M8 124H52L46 134H14Z" fill="url(#rr-pewter-rim)" />
      <path d="M26 134H34V150H26Z" fill="url(#rr-pewter-rim)" />
      <ellipse cx="30" cy="154" rx="20" ry="5" fill="url(#rr-pewter-rim)" />
    </svg>
  );
}

/* ── the still life ────────────────────────────────────────────────────── */

const PEEL = helixPaths(842, 548, 196, 3.25, 26, 12);

/**
 * The front page's tableau: a pewter charger of pearls, an oyster, a roemer of
 * pale wine, a rutabaga, a candle, and a lemon half peeled with the peel hanging
 * over the ledge, all on black velvet. The groups carry classes the home page's
 * pinned scene drives (light, peel, pearls, fly); with no script it is simply
 * lit and finished.
 */
export function StillLife({ className = '' }: { className?: string }) {
  return (
    <svg className={`rr-still ${className}`.trim()} viewBox="0 0 1200 800" aria-hidden="true" focusable="false" preserveAspectRatio="xMidYMax slice">
      {/* The ledge, its moulded front edge, and the velvet falling behind it. */}
      <rect x="0" y="590" width="1200" height="210" fill="url(#rr-wood)" />
      <path d="M0 590H1200" stroke="url(#rr-gilt)" strokeWidth="1.2" opacity="0.7" />
      <path d="M0 602H1200" stroke="#5a4330" strokeWidth="0.8" opacity="0.6" />

      {/* Roemer: prunted stem, pale wine, a window caught in the bowl. */}
      <g className="rr-still-roemer">
        <path d="M344 430C340 380 352 330 388 318C424 330 436 380 432 430Z" fill="rgba(206,224,170,0.10)" stroke="rgba(230,240,210,0.55)" strokeWidth="1.4" />
        <path d="M349 392C352 410 360 424 388 426C416 424 424 410 427 392Z" fill="rgba(222,196,108,0.42)" />
        <path d="M362 338C358 352 356 372 358 392" stroke="#fff" strokeWidth="2.2" opacity="0.45" fill="none" strokeLinecap="round" />
        <path d="M372 430H404V520H372Z" fill="rgba(110,140,80,0.35)" stroke="rgba(190,214,150,0.45)" />
        {[448, 470, 492].map((y) => (
          <circle key={y} cx="388" cy={y} r="7" fill="rgba(150,180,100,0.5)" stroke="rgba(214,232,180,0.6)" />
        ))}
        <path d="M352 586C356 552 372 528 388 520C404 528 420 552 424 586Z" fill="rgba(110,140,80,0.3)" stroke="rgba(190,214,150,0.45)" />
      </g>

      {/* Pewter charger, tipped toward us. */}
      <g className="rr-still-plate">
        <ellipse cx="610" cy="586" rx="250" ry="34" fill="#050404" opacity="0.7" />
        <ellipse cx="610" cy="566" rx="244" ry="52" fill="url(#rr-pewter)" />
        <ellipse cx="610" cy="562" rx="196" ry="38" fill="none" stroke="url(#rr-pewter-rim)" strokeWidth="2" />
        <ellipse cx="610" cy="560" rx="186" ry="34" fill="rgba(0,0,0,0.18)" />
      </g>

      {/* Oyster on the charger. */}
      <g className="rr-still-oyster">
        <path d="M470 552C480 520 540 512 572 530C590 542 584 566 556 572C522 580 476 574 470 552Z" fill="#cfd3cc" stroke="#6f746f" strokeWidth="1.2" />
        <path d="M486 552C500 534 540 530 562 542" fill="none" stroke="#8d938d" strokeWidth="1" />
        <path d="M494 556C512 546 538 546 552 552" fill="none" stroke="#e9ece6" strokeWidth="1.2" />
        <ellipse cx="528" cy="552" rx="22" ry="9" fill="#e7e1d0" opacity="0.8" />
      </g>

      {/* Nine pearls, one per course, at their dyes. */}
      <g className="rr-still-pearls">
        {[
          ['birch-caviar', 640, 548, 9],
          ['rye-espuma', 676, 556, 15],
          ['oyster-reverse', 712, 544, 13],
          ['rutabaga-400', 616, 562, 19],
          ['cod-nitro', 756, 560, 16],
          ['marrow-pearls', 668, 576, 8],
          ['reindeer-smoke', 712, 578, 17],
          ['cloudberry-frozen', 590, 584, 14],
          ['gravel', 760, 586, 10],
        ].map(([id, x, y, r]) => (
          <g key={id as string} className="rr-still-pearl" style={{ ['--pearl' as string]: PEARL_VAR[id as string] }}>
            <circle cx={x as number} cy={y as number} r={r as number} className="rr-pearl-body" />
            <circle cx={x as number} cy={y as number} r={r as number} fill="url(#rr-shade)" />
            <circle cx={x as number} cy={y as number} r={r as number} fill="url(#rr-sheen)" />
          </g>
        ))}
      </g>

      {/* The lemon, peeled back to the pith, its peel twisting down over the ledge. */}
      <g className="rr-still-lemon">
        <ellipse cx="842" cy="508" rx="84" ry="66" fill="url(#rr-lemon)" />
        <path d="M830 452C860 470 872 506 860 548C900 540 924 510 922 484C910 462 872 446 830 452Z" fill="#f4ecd2" opacity="0.92" />
        <path d="M852 468C870 486 876 510 866 534" fill="none" stroke="#e4d6a8" strokeWidth="1.2" />
        <circle cx="924" cy="500" r="3" fill="#6e4c06" />
      </g>
      <g className="rr-still-peel" fill="none" strokeLinecap="round">
        <path className="rr-still-peel-back" d={PEEL.back} stroke="#7a5506" strokeWidth="9" pathLength={1} />
        <path className="rr-still-peel-front" d={PEEL.front} stroke="url(#rr-peel)" strokeWidth="11" pathLength={1} />
        <path className="rr-still-peel-pith" d={PEEL.front} stroke="#f6edd0" strokeWidth="3" opacity="0.75" pathLength={1} />
      </g>

      {/* Rutabaga: purple shoulder, cream belly, a root and two leaves. */}
      <g className="rr-still-rutabaga">
        <path d="M1010 470C1030 448 1040 410 1030 380M1020 470C1050 452 1080 430 1092 400" fill="none" stroke="#4f6b3a" strokeWidth="5" strokeLinecap="round" />
        <circle cx="1020" cy="530" r="62" fill="#e6d3a6" />
        <path d="M958 522C964 486 990 466 1020 466C1050 466 1076 486 1082 522C1060 506 980 506 958 522Z" fill="#6b2d5c" />
        <circle cx="1020" cy="530" r="62" fill="url(#rr-shade)" />
        <path d="M1020 592C1022 604 1018 616 1024 628" stroke="#b39d6c" strokeWidth="2" fill="none" />
      </g>

      {/* A fly on the lemon: the vanitas' reminder. */}
      <g className="rr-still-fly" transform="translate(806 480) rotate(-24)">
        <ellipse cx="0" cy="0" rx="5" ry="3" fill="#14110d" />
        <ellipse cx="-2" cy="-4" rx="5" ry="2.4" fill="rgba(220,230,240,0.55)" transform="rotate(-30)" />
        <ellipse cx="2" cy="-4" rx="5" ry="2.4" fill="rgba(220,230,240,0.45)" transform="rotate(30)" />
      </g>

      {/* The candle, lit. */}
      <g className="rr-still-candle" transform="translate(150 360)">
        <circle className="rr-candle-glow" cx="30" cy="30" r="150" fill="url(#rr-glow)" />
        <path className="rr-candle-flame" d="M30 -6C38 12 44 24 40 38C37 46 23 46 20 38C16 24 22 12 30 -6Z" fill="url(#rr-flame)" />
        <path d="M30 38V46" stroke="#2a1d12" strokeWidth="2" />
        <rect x="16" y="46" width="28" height="140" rx="3" fill="#efe3c4" />
        <rect x="16" y="46" width="9" height="140" fill="#fffaf0" opacity="0.5" />
        <path d="M-4 186H64L54 200H6Z" fill="url(#rr-pewter-rim)" />
        <path d="M24 200H36V220H24Z" fill="url(#rr-pewter-rim)" />
        <ellipse cx="30" cy="226" rx="34" ry="8" fill="url(#rr-pewter-rim)" />
      </g>
    </svg>
  );
}
