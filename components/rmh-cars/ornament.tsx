/**
 * The Royal Mews' ornament, drawn as inline SVG: the gilt a coachbuilder lays on
 * a state coach, read for a modern fleet.
 *
 * Vocabulary (no two of the venture sites share one): the carriage wheel with
 * an acanthus hub, the C-spring scroll, the coach-door corner, the crown on the
 * door panel, the double coach line, the hammercloth fringe. Every stroke that
 * draws itself carries `data-draw` and `pathLength={1}`, so the motion layer
 * (`motion/useMewsMotion.ts`) can draw any of them with one dash rule whatever
 * the drawing's scale. All of it is decoration: `aria-hidden`, never under text.
 */
import type { CSSProperties } from 'react';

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

/**
 * A state-coach wheel: tyre, felloe, tapered spokes and an acanthus rosette at
 * the hub. `data-spin` on the inner group lets the motion layer roll it.
 */
export function CoachWheel({ spokes = 14, className, style }: { spokes?: number; className?: string; style?: CSSProperties }) {
  const spokeList = Array.from({ length: spokes }, (_, i) => (i * 360) / spokes);
  const petals = Array.from({ length: 8 }, (_, i) => i * 45);
  return (
    <svg viewBox="-50 -50 100 100" className={className} style={style} aria-hidden="true" focusable="false">
      <g data-spin="">
        <circle r="47" fill="none" stroke="url(#rmhc-gilt)" strokeWidth="3.2" data-draw="" pathLength={1} />
        <circle r="42" fill="none" stroke="url(#rmhc-gilt)" strokeWidth="1.2" data-draw="" pathLength={1} />
        <circle r="44.5" fill="none" stroke="#b0172f" strokeWidth="1" strokeDasharray="2 3" opacity="0.8" />
        {spokeList.map((a) => (
          <path
            key={a}
            d="M-1.6 -11 L-0.7 -41 L0.7 -41 L1.6 -11 Z"
            transform={`rotate(${a})`}
            fill="url(#rmhc-gilt)"
            stroke="#3a2a0c"
            strokeWidth="0.3"
          />
        ))}
        <circle r="12" fill="#1c070c" stroke="url(#rmhc-gilt)" strokeWidth="1.4" />
        {petals.map((a) => (
          <path
            key={a}
            d="M0 -3 C3 -5 4 -9 0 -11.5 C-4 -9 -3 -5 0 -3 Z"
            transform={`rotate(${a})`}
            fill="url(#rmhc-gilt)"
            stroke="#3a2a0c"
            strokeWidth="0.25"
          />
        ))}
        <circle r="3.4" fill="url(#rmhc-boss)" />
      </g>
    </svg>
  );
}

/** The corner of a coach door's gilt lining: double bracket, a C-scroll volute and an acanthus leaf. */
export function CornerFiligree({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 72 72" className={className} aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rmhc-gilt)" strokeLinecap="round" strokeLinejoin="round">
        <path d="M2 70 V20 Q2 2 20 2 H70" strokeWidth="2.2" data-draw="" pathLength={1} />
        <path d="M9 70 V24 Q9 9 24 9 H70" strokeWidth="1" data-draw="" pathLength={1} />
        <path
          d="M16 54 C16 34 30 18 52 16 C40 22 32 30 32 40 C32 47 40 48 41 42 C42 37 37 35 34 38"
          strokeWidth="1.6"
          data-draw=""
          pathLength={1}
        />
        <path d="M52 16 C58 12 64 12 69 15 C63 16 59 20 57 25 C55 21 54 18 52 16 Z" strokeWidth="1.2" data-draw="" pathLength={1} />
        <path d="M16 54 C12 58 12 64 15 69 C16 63 20 59 25 57 C21 55 18 54 16 54 Z" strokeWidth="1.2" data-draw="" pathLength={1} />
      </g>
      <circle cx="17" cy="17" r="3.2" fill="url(#rmhc-boss)" />
    </svg>
  );
}

/** A coach-door crown: band, five points with pearls and a cross. */
export function Crown({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 64 44" className={className} aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rmhc-gilt)" strokeLinejoin="round" strokeLinecap="round">
        <path d="M9 34 L5 15 L18 25 L24 10 L32 23 L40 10 L46 25 L59 15 L55 34 Z" strokeWidth="1.8" data-draw="" pathLength={1} />
        <path d="M9 34 H55 V40 H9 Z" strokeWidth="1.8" data-draw="" pathLength={1} />
        <path d="M32 2 V9 M28.5 5.5 H35.5" strokeWidth="1.6" data-draw="" pathLength={1} />
      </g>
      <g fill="url(#rmhc-boss)">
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

/** The centre of a coach line: two C-springs back to back around a rosette. */
export function SpringFlourish({ className }: { className?: string }) {
  const half = 'M52 14 C42 14 38 5 29 7 C22 9 22 19 29 19 C34 19 34 13 30 13 M29 7 C20 4 10 10 2 14';
  return (
    <svg viewBox="0 0 120 28" className={className} aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rmhc-gilt)" strokeWidth="1.5" strokeLinecap="round">
        <path d={half} data-draw="" pathLength={1} />
        <path d={half} transform="translate(120 0) scale(-1 1)" data-draw="" pathLength={1} />
      </g>
      <circle cx="60" cy="14" r="6" fill="#1c070c" stroke="url(#rmhc-gilt)" strokeWidth="1.4" />
      <circle cx="60" cy="14" r="2.6" fill="url(#rmhc-boss)" />
    </svg>
  );
}

/** A double coach line with the spring flourish at its centre. The motion layer grows the lines out from it. */
export function Coachline({ className = '' }: { className?: string }) {
  return (
    <div className={`rmhc-coachline ${className}`.trim()} aria-hidden="true">
      <span className="rmhc-coachline-rule" />
      <SpringFlourish className="rmhc-coachline-mark" />
      <span className="rmhc-coachline-rule" />
    </div>
  );
}

/** Four filigree corners and an optional crown, laid over a framed box (`.rmhc-frame`). */
export function FrameOrnament({ crown = false }: { crown?: boolean }) {
  return (
    <>
      <CornerFiligree className="rmhc-corner rmhc-corner-ss" />
      <CornerFiligree className="rmhc-corner rmhc-corner-se" />
      <CornerFiligree className="rmhc-corner rmhc-corner-es" />
      <CornerFiligree className="rmhc-corner rmhc-corner-ee" />
      {crown ? <Crown className="rmhc-frame-crown" /> : null}
    </>
  );
}

/** An acanthus frieze: a running scroll, repeated across the band. */
export function AcanthusFrieze({ className = '' }: { className?: string }) {
  return (
    <svg className={`rmhc-frieze ${className}`.trim()} aria-hidden="true" focusable="false" preserveAspectRatio="none">
      <rect width="100%" height="100%" fill="url(#rmhc-acanthus)" />
    </svg>
  );
}
