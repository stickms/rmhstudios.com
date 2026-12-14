/**
 * "Not here": a content stroke ending in the tick, one sentence saying what happened, then where to read it instead
 * (FINAL.md sections 3 and 8.8). The drawing is `aria-hidden`; the sentence carries it. Used for the five reasons a
 * paper has no PDF here, the viewer's own failures and the local reader's refusals.
 */
import type { ReactNode } from 'react';

export function ReaderNot({ children, actions, alert = false }: { children: ReactNode; actions?: ReactNode; alert?: boolean }) {
  return (
    <div className="rr-wrap rd-gone" role={alert ? 'alert' : undefined}>
      <p className="rd-gone-line">
        <span className="rd-gone-mark" aria-hidden="true">
          <span className="rd-gone-stroke" />
          <span className="rr-tick" />
        </span>
        <span>{children}</span>
      </p>
      {actions ? <div className="rd-gone-acts">{actions}</div> : null}
    </div>
  );
}
