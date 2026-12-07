/**
 * What is left of the Cathedral of compute's ornament, drawn as inline SVG: the filigree corners of a frame and the busbar
 * divider, which Tour and Contact still wear.
 *
 * Every piece is line work in `currentColor` (the gilt, set by CSS) with the strokes the `Draw` motion primitive
 * strokes in marked `data-draw` and carrying `pathLength="1"`, and the glass and gold leaf behind them marked
 * `data-gild`. The busbar is the divider because a busbar is what carries power between the rooms of a hall. All of it is
 * `aria-hidden`.
 *
 * Ornament frames content and never sits under body text: frames draw in the padding of their box, and the
 * full-bleed drawings sit behind display type only.
 */

/* ── filigree corners ────────────────────────────────────────────────────── */

/**
 * One acanthus corner: a double gilt bracket, a volute rolling out of it and a leaf along each arm. CSS places four
 * of them in a frame's corners and mirrors three, so the scroll always turns inward.
 */
function CornerPiece({ className }: { className: string }) {
  return (
    <svg className={`dc-corner ${className}`} viewBox="0 0 96 96" aria-hidden="true" focusable="false">
      <path data-draw pathLength={1} d="M4 92V14Q4 4 14 4h78" />
      <path data-draw pathLength={1} d="M11 92V20q0-9 9-9h72" />
      <path data-draw pathLength={1} d="M22 58c0-22 14-36 36-36 14 0 21 11 13 18-6 5-13-1-9-6" />
      <path data-draw pathLength={1} d="M22 58c-1 10 4 16 10 16 5 0 7-6 3-9" />
      <path data-draw pathLength={1} d="M30 34c8 6 12 15 9 26-5-9-9-16-9-26z" />
      <path
        data-draw
        pathLength={1}
        d="M40 92c2-12 9-20 20-22-4 10-11 17-20 22zM92 40c-12 2-20 9-22 20 10-4 17-11 22-20z"
      />
      <circle data-gild cx="14" cy="14" r="4.5" />
      <circle data-draw pathLength={1} cx="58" cy="58" r="3" />
    </svg>
  );
}

/** The four filigree corners of a frame. The frame itself (`.dc-frame`) supplies the layered gilt borders. */
export function FrameCorners() {
  return (
    <>
      <CornerPiece className="dc-corner-ss" />
      <CornerPiece className="dc-corner-se" />
      <CornerPiece className="dc-corner-es" />
      <CornerPiece className="dc-corner-ee" />
    </>
  );
}

/* ── the busbar divider ──────────────────────────────────────────────────── */

/**
 * The divider between sections: three gilded bars, the way a busway runs between the rooms of a hall, broken at the
 * centre by a quatrefoil medallion. The bars are CSS; the medallion is drawn.
 */
export function Busbar({ className = '' }: { className?: string }) {
  return (
    <div className={`dc-busbar ${className}`.trim()} aria-hidden="true">
      <span className="dc-busbar-bars" />
      <svg className="dc-busbar-medal" viewBox="0 0 64 64" focusable="false">
        <path
          data-draw
          pathLength={1}
          d="M32 6c7 0 12 6 12 12 6 0 12 5 12 14s-6 14-12 14c0 6-5 12-12 12s-12-6-12-12c-6 0-12-5-12-14s6-14 12-14c0-6 5-12 12-12z"
        />
        <circle data-draw pathLength={1} cx="32" cy="32" r="9" />
        <circle data-gild cx="32" cy="32" r="4" />
      </svg>
      <span className="dc-busbar-bars" />
    </div>
  );
}
