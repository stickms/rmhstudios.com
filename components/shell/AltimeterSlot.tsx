import { useEffect, useState, type ComponentType } from 'react';

/**
 * The altimeter (Altimeter.tsx) arrives in its own chunk once the page is idle: no page needs it for its first paint,
 * and it is fixed or zero-width sticky, so nothing moves when it appears. Not on the server.
 */
export function AltimeterSlot() {
  const [Altimeter, setAltimeter] = useState<ComponentType | null>(null);
  useEffect(() => {
    let gone = false;
    const load = () =>
      void import('./Altimeter').then((m) => {
        if (!gone) setAltimeter(() => m.Altimeter);
      });
    const idle = (window as { requestIdleCallback?: Window['requestIdleCallback'] }).requestIdleCallback;
    const id = idle ? idle.call(window, load, { timeout: 3000 }) : window.setTimeout(load, 600);
    return () => {
      gone = true;
      if (idle) window.cancelIdleCallback?.(id);
      else window.clearTimeout(id);
    };
  }, []);
  return Altimeter ? <Altimeter /> : null;
}
