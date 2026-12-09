/**
 * The Royal Mews' ornament, drawn as inline SVG: the gilt a coachbuilder lays on
 * a state coach, read for a modern fleet.
 *
 * Vocabulary: the crown on the Mews' chrome, and the gilt gradients it paints with. Every stroke that
 * draws itself carries `data-draw` and `pathLength={1}`, so the motion layer
 * can draw any of them with one dash rule whatever
 * the drawing's scale. All of it is decoration: `aria-hidden`, never under text.
 */

/** The gradients every ornament paints with. Rendered once by the layout. */
export function GiltDefs() {
  return (
    <svg className="rmhc-defs" aria-hidden="true" focusable="false" width="0" height="0">
      <defs>
        <linearGradient id="rmhc-gilt" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#8a6a26" />
          <stop offset="0.32" stopColor="#f2d98f" />
          <stop offset="0.52" stopColor="#c9a14a" />
          <stop offset="0.7" stopColor="#fff1c2" />
          <stop offset="1" stopColor="#8a6a26" />
        </linearGradient>
        <linearGradient id="rmhc-lacquer" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#7a1a2c" />
          <stop offset="0.55" stopColor="#3a0d16" />
          <stop offset="1" stopColor="#1c070c" />
        </linearGradient>
        <radialGradient id="rmhc-boss" cx="0.4" cy="0.35" r="0.7">
          <stop offset="0" stopColor="#fff1c2" />
          <stop offset="0.5" stopColor="#d4af5a" />
          <stop offset="1" stopColor="#6e5320" />
        </radialGradient>
        <pattern id="rmhc-acanthus" width="96" height="32" patternUnits="userSpaceOnUse">
          <path
            d="M0 24 C16 24 18 8 34 8 C46 8 48 20 40 21 C35 22 35 15 39 15 M48 8 C64 8 66 24 82 24 C92 24 96 16 96 16"
            fill="none"
            stroke="#d4af5a"
            strokeWidth="1.3"
            strokeLinecap="round"
          />
          <path d="M60 14 C64 10 70 10 72 14 C68 14 66 16 64 19 Z" fill="#d4af5a" opacity="0.7" />
          <circle cx="16" cy="20" r="1.6" fill="#b0172f" />
        </pattern>
      </defs>
    </svg>
  );
}


/** A coach-door crown: band, five points with pearls and a cross. */
export function Crown({ className, solid = false }: { className?: string; solid?: boolean }) {
  return (
    <svg viewBox="0 0 64 44" className={className} aria-hidden="true" focusable="false">
      <g fill="none" stroke={solid ? 'currentColor' : 'url(#rmhc-gilt)'} strokeLinejoin="round" strokeLinecap="round">
        <path d="M9 34 L5 15 L18 25 L24 10 L32 23 L40 10 L46 25 L59 15 L55 34 Z" strokeWidth="1.8" data-draw="" pathLength={1} />
        <path d="M9 34 H55 V40 H9 Z" strokeWidth="1.8" data-draw="" pathLength={1} />
        <path d="M32 2 V9 M28.5 5.5 H35.5" strokeWidth="1.6" data-draw="" pathLength={1} />
      </g>
      <g fill={solid ? 'currentColor' : 'url(#rmhc-boss)'}>
        <circle cx="5" cy="15" r="2.4" />
        <circle cx="24" cy="10" r="2.4" />
        <circle cx="40" cy="10" r="2.4" />
        <circle cx="59" cy="15" r="2.4" />
        <circle cx="20" cy="37" r="1.6" />
        <circle cx="32" cy="37" r="1.6" />
        <circle cx="44" cy="37" r="1.6" />
      </g>
    </svg>
  );
}
