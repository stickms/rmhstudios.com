import { useEffect, useLayoutEffect, useRef } from 'react';
import { Tempo, rootTempoTarget } from '@/lib/tempo';

let shared: Tempo | null = null;

/**
 * Install the pace reader (lib/tempo.ts) for the site: navigations, scrolls and quick presses set `data-tempo` and
 * `--tempo` on <html>, which the shell's motion multiplies its durations by. `pathname` is the rendered page's; a
 * change is a navigation, read in a layout effect so the arrival that follows it (ShellEffects) already sees the level.
 */
export function useTempo(pathname: string): void {
  useEffect(() => {
    const tempo = new Tempo(rootTempoTarget(document.documentElement));
    shared = tempo;
    const onScroll = () => tempo.scrolled(window.scrollY, performance.now());
    const onPress = (e: PointerEvent) => {
      if (e.isPrimary) tempo.pressed(performance.now());
    };
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('pointerdown', onPress, { passive: true, capture: true });
    return () => {
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('pointerdown', onPress, { capture: true });
      tempo.dispose();
      if (shared === tempo) shared = null;
    };
  }, []);

  const first = useRef(true);
  useLayoutEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    shared?.navigated(performance.now());
  }, [pathname]);
}

/** True while the reader is rushing: an entrance would only be in the way. */
export function rushing(): boolean {
  return typeof document !== 'undefined' && document.documentElement.getAttribute('data-tempo') === 'rush';
}
