/**
 * The rail mark: two rails and seven rungs, one for each stage of the pipeline. A page lights the rung of the stage
 * it serves; the 404 draws the ladder with one rung missing and the error page with one rung snapped. Original
 * drawing for the project (public/images/rmhladder/CREDITS.md lists it as ours).
 *
 * The lit rung is one element that moves (CSS transition on transform) rather than a rung that is redrawn. A lit rung is longer, thicker and reaches past the rails, so it is not told apart by colour alone.
 */

const RUNGS = [1, 2, 3, 4, 5, 6, 7] as const;
/** Rung 1 is the foot of the ladder (bottom of the drawing). */
const rungY = (n: number) => 25 - (n - 1) * 3.7;

export function RailMark({
  lit = 0,
  missing = 0,
  snapped = 0,
  className = '',
  title,
}: {
  lit?: number;
  missing?: number;
  snapped?: number;
  className?: string;
  title?: string;
}) {
  return (
    <svg
      className={`lx-rail ${className}`}
      viewBox="0 0 20 28"
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      focusable="false"
    >
      <path className="lx-rail__side" d="M3.5 0.5V27.5M16.5 0.5V27.5" />
      {RUNGS.map((n) => {
        const y = rungY(n);
        if (n === missing) {
          return <path key={n} className="lx-rail__ghost" d={`M3.5 ${y}H16.5`} />;
        }
        if (n === snapped) {
          return (
            <g key={n}>
              <path className="lx-rail__rung" d={`M3.5 ${y + 0.3}L8.2 ${y - 0.4}`} />
              <path className="lx-rail__rung" d={`M12 ${y + 1.6}L16.5 ${y + 2.6}`} />
            </g>
          );
        }
        return <path key={n} className="lx-rail__rung" d={`M3.5 ${y}H16.5`} />;
      })}
      {lit > 0 ? (
        // One lit rung that slides to the page's rung when the route changes (transform, 220ms; stilled by reduced
        // motion). It is longer, thicker and reaches past the rails, so it is not told apart by colour alone.
        <path
          className="lx-rail__rung lx-rail__rung--lit"
          d={`M1.2 ${rungY(1)}H18.8`}
          style={{ transform: `translateY(${rungY(lit) - rungY(1)}px)` }}
        />
      ) : null}
    </svg>
  );
}
