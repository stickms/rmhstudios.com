/**
 * The fare, set as the biggest thing on the screen: DM Mono Bold, tabular, rolling to the new figure over 240ms on the house ease when
 * the class or the route changes (instantly under reduced motion). Read out once, at its final value; the rolling
 * digits are hidden from a screen reader.
 */
import { useEffect, useRef, useState } from 'react';
import { CARS_EASE } from '@/lib/rmh-cars/motion';
import { animate } from 'framer-motion';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { motionStill } from '@/lib/appearance/prefs';

export function FareFigure({ cents, size = 'xl' }: { cents: number | null; size?: 'xl' | 'l' }) {
  const fmt = useLocaleFormat();
  const [shown, setShown] = useState(cents ?? 0);
  const from = useRef(cents ?? 0);
  useEffect(() => {
    if (cents == null) return;
    // Still: the Globe motion setting, or the OS preference.
    const still = typeof window === 'undefined' || motionStill() || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (still || from.current === cents) {
      from.current = cents;
      setShown(cents);
      return;
    }
    const roll = animate(from.current, cents, { duration: 0.24, ease: CARS_EASE, onUpdate: (v) => setShown(Math.round(v)) });
    from.current = cents;
    return () => roll.stop();
  }, [cents]);
  const money = (c: number) => fmt.number(c / 100, { style: 'currency', currency: 'USD' });
  return (
    <p className="rd-figure" data-size={size} data-empty={cents == null ? 'yes' : 'no'}>
      <span aria-hidden="true">{cents == null ? '$ — —' : money(shown)}</span>
      {cents == null ? null : <span className="rd-sr">{money(cents)}</span>}
    </p>
  );
}
