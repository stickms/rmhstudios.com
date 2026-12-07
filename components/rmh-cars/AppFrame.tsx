/**
 * The frame the rider and driver apps sit in: a short gilt-edged header in the
 * Mews' own type, then the app itself inside `.rmhc-app`, which re-points the
 * `--site-*` tokens the rideshare components read at coach lacquer and gilt.
 * The apps keep the rideshare's tested controls; only their dress changes.
 */
import type { ReactNode } from 'react';
import { Coachline } from './ornament';

export function AppFrame({
  title,
  kicker,
  wide,
  children,
}: {
  title: string;
  kicker?: string;
  wide?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={wide ? 'rmhc-appframe rmhc-appframe-wide' : 'rmhc-appframe'}>
      <header className="rmhc-appframe-head rmhc-wrap">
        {kicker ? <p className="rmhc-kicker">{kicker}</p> : null}
        <h1 className="rmhc-title">{title}</h1>
        <Coachline />
      </header>
      <div className="rmhc-app">{children}</div>
    </div>
  );
}
