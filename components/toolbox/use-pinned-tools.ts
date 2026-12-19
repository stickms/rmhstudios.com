import { useCallback, useEffect, useMemo } from 'react';
import { readJson } from '@/lib/core/persist';
import { useLayoutPrefs } from '@/components/shell/use-layout-prefs';
import { TOOLBOX_PINS_KEY, parseToolPins, toggleToolPin } from '@/lib/toolbox/pins';
import { useLayoutStore } from '@/stores/layoutStore';

const EMPTY: string[] = [];

/**
 * The tools pinned to the top of the hub. A member's pins are saved to their account with the rest of the layout
 * (stores/layoutStore.ts) and come with the page, so the server render already draws them; signed out they stay on
 * this device, and the pinned group arrives after load. A change made in another tab arrives through the `storage`
 * event.
 */
export function usePinnedTools(): { pins: string[]; toggle: (slug: string) => void } {
  const seed = useLayoutPrefs();
  const hydrated = useLayoutStore((s) => s.hydrated);
  const stored = useLayoutStore((s) => s.toolPins);
  const raw = hydrated ? stored : (seed?.toolPins ?? EMPTY);
  const pins = useMemo(() => (raw.length ? parseToolPins(raw) : EMPTY), [raw]);

  useEffect(() => {
    const onStorage = (event: StorageEvent) => {
      if (event.key !== TOOLBOX_PINS_KEY) return;
      useLayoutStore.setState({ toolPins: parseToolPins(readJson<unknown>(TOOLBOX_PINS_KEY, [])) });
    };
    window.addEventListener('storage', onStorage);
    return () => window.removeEventListener('storage', onStorage);
  }, []);

  const toggle = useCallback((slug: string) => {
    const state = useLayoutStore.getState();
    state.setToolPins(toggleToolPin(parseToolPins(state.toolPins), slug));
  }, []);
  return { pins, toggle };
}
