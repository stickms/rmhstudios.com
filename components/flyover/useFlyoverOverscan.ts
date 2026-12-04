import { useEffect, useState } from 'react';
import { onFlyover } from '@/lib/flyover/bridge';
import { WINDOW_ABOVE } from '@/lib/flyover/constants';

/** The states in which the scene is posed and a windowed list's wall needs rows above the viewport. */
const POSED = new Set(['loading', 'entering', 'active', 'paused', 'leaving']);

/**
 * The extra px of overscan a windowed list adds above the viewport while the flyover is active, so the wall behind the
 * reader has rows to pose (plan §How a surface opts in, step 3): `WINDOW_ABOVE` viewport heights, and 0 whenever the
 * flyover is off, failed or has not started, so a windowed list renders exactly as it did before. Read from the
 * bridge's `state` event; the server render and the first client render are 0.
 */
export function useFlyoverOverscan(): number {
  const [active, setActive] = useState(false);
  const [height, setHeight] = useState(0);
  useEffect(() => {
    const read = (): void => setHeight(window.innerHeight);
    read();
    // The bridge does not replay: a list that mounts while the flyover is already running reads its marker instead.
    setActive(document.documentElement.hasAttribute('data-flyover-active'));
    window.addEventListener('resize', read, { passive: true });
    const off = onFlyover('state', (s) => setActive(typeof s === 'string' && POSED.has(s)));
    return () => {
      window.removeEventListener('resize', read);
      off();
    };
  }, []);
  return active ? WINDOW_ABOVE * height : 0;
}
