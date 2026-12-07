/**
 * An odometer: the amount as a row of wheels that turn to the digit when it changes (the driver cockpit's earnings).
 * The wheels are drawn for the eye and hidden from a screen reader, which is given the formatted amount once. The
 * wheel labels are the reader's own digits (`useLocaleFormat`), so a language with its own numerals turns its own.
 * Under reduced motion the wheels are set to the digit without turning.
 */
import { useEffect, useState } from 'react';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

export function Odometer({ cents, size = 'xl' }: { cents: number; size?: 'xl' | 'l' }) {
  const fmt = useLocaleFormat();
  const [shown, setShown] = useState(0);
  useEffect(() => {
    const still = typeof window === 'undefined' || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (still) {
      setShown(cents);
      return;
    }
    const id = window.setTimeout(() => setShown(cents), 80);
    return () => window.clearTimeout(id);
  }, [cents]);
  const money = (c: number) => fmt.number(c / 100, { style: 'currency', currency: 'USD' });
  const digits = Array.from({ length: 10 }, (_, i) => fmt.number(i));
  // The wheels show `shown` (it starts at zero and turns up to the amount); the text for a reader is always the amount.
  const chars = Array.from(money(shown));
  return (
    <p className="dv-odo" data-size={size}>
      <span className="rd-sr">{money(cents)}</span>
      <span className="dv-odo-row" aria-hidden="true" dir="ltr">
        {chars.map((ch, i) => {
          const at = digits.indexOf(ch);
          const fromEnd = chars.length - i;
          return at >= 0 ? (
            <span key={`w${fromEnd}`} className="dv-wheel" style={{ '--d': at } as React.CSSProperties}>
              <span className="dv-strip">
                {digits.map((d, k) => (
                  <span key={k}>{d}</span>
                ))}
              </span>
            </span>
          ) : (
            <span key={`s${fromEnd}`} className="dv-sep">
              {ch}
            </span>
          );
        })}
      </span>
    </p>
  );
}
