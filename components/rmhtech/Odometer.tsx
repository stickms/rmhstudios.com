/**
 * A mechanical odometer: eleven wheels, each a strip of the digits 0 to 9 and 0 again, that roll to a value written
 * straight to the DOM (no React state per frame), so a scroll handler can drive it at frame rate. A wheel turns over
 * only while the wheel below it is passing from 9 to 0, as on a real one. Leading wheels with nothing to show are
 * hidden. Digits are grouped in threes with a thin gap.
 */
import { forwardRef } from 'react';

export const ODO_WHEELS = 11;
const STRIP = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];

/** Writes `value` (1 to 99,999,999,999) onto an odometer element. */
export function setOdometer(root: HTMLElement, value: number) {
  const v = Math.max(1, Math.min(value, 10 ** ODO_WHEELS - 1));
  const shown = Math.floor(Math.log10(v)) + 1;
  const wheels = root.children;
  for (let k = 0; k < ODO_WHEELS; k++) {
    const wheel = wheels[ODO_WHEELS - 1 - k] as HTMLElement;
    const visible = k < shown;
    if (wheel.hidden === visible) wheel.hidden = !visible;
    if (!visible) continue;
    const x = v / 10 ** k;
    const frac = x - Math.floor(x);
    const turn = k === 0 ? frac : Math.min(1, Math.max(0, (frac - 0.9) / 0.1));
    const pos = (Math.floor(x) % 10) + turn;
    const strip = wheel.firstElementChild as HTMLElement;
    // A wrap (9 to 0 or back) jumps instead of rolling the whole strip the long way round.
    const before = Number(wheel.dataset.d ?? pos);
    const jump = Math.abs(before - pos) > 4;
    wheel.dataset.d = String(pos);
    if (jump) strip.style.transition = 'none';
    strip.style.transform = `translateY(${-pos}em)`;
    if (jump) {
      void strip.offsetHeight;
      strip.style.transition = '';
    }
  }
}

/** Server markup shows "1": every wheel but the last hidden, the last rolled to 1. The page writes the live value. */
export const Odometer = forwardRef<HTMLSpanElement, { className?: string }>(function Odometer(
  { className = '' },
  ref,
) {
  return (
    <span ref={ref} className={`ai-odo ${className}`.trim()} aria-hidden="true">
      {Array.from({ length: ODO_WHEELS }, (_, i) => {
        const k = ODO_WHEELS - 1 - i;
        return (
          <span key={k} className={k > 0 && k % 3 === 0 ? 'ai-w ai-w-gap' : 'ai-w'} hidden={k > 0}>
            <span className="ai-w-strip" style={k === 0 ? { transform: 'translateY(-1em)' } : undefined}>
              {STRIP.map((d, n) => (
                <span key={n}>{d}</span>
              ))}
            </span>
          </span>
        );
      })}
    </span>
  );
});
