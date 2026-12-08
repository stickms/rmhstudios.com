/**
 * An axis break: a short panel (about 0.3 of a screen) standing for a long empty span of the axis, drawn the way a
 * chart draws one: two slashes across the axis line, with what is skipped written beside them.
 *
 * ```tsx
 * <Break label={t('ax-history-break-1', { defaultValue: '324 years' })} from={1397} to={1721} />
 * ```
 *
 * `from` and `to` are the axis values at the break's two edges. The rail's readout runs from one to the other across
 * the break (tape-math's `xAt` reads `data-x` and `data-x-end`), so the numbers stay true to the span it stands for.
 * Not a stop: Back and Forward pass over it.
 */
export interface BreakProps {
  /** What is skipped, in words ("324 years", "Three decades"). Printed, and read by assistive tech. */
  label: string;
  /** The axis value at the break's inline start. */
  from: number;
  /** The axis value at its inline end. */
  to: number;
  tone?: 'paper' | 'tint' | 'deep';
  className?: string;
}

export function Break({ label, from, to, tone = 'paper', className = '' }: BreakProps) {
  return (
    <div
      className={`rc-panel rc-break rc-tone-${tone} ${className}`.trim()}
      data-rc-panel=""
      data-x={String(from)}
      data-x-end={String(to)}
      role="separator"
      aria-label={label}
    >
      <svg className="rc-break-slashes" viewBox="0 0 32 32" aria-hidden="true" focusable="false">
        <path d="M5 26 15 6M17 26 27 6" />
      </svg>
      <p className="rc-break-label rc-t-axis" aria-hidden="true">
        {label}
      </p>
    </div>
  );
}
