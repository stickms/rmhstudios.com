import { useCallback, useSyncExternalStore } from 'react';
import { readJson, readString, writeJson } from '@/lib/core/persist';
import { TOOLBOX_PINS_KEY, parseToolPins, toggleToolPin } from '@/lib/toolbox/pins';

/**
 * The tools pinned to the top of the hub, from localStorage. The server render and the first client paint see no pins
 * (the server snapshot), so hydration matches, and the pinned group arrives after it. A change in another tab arrives
 * through the `storage` event.
 */
const listeners = new Set<() => void>();
let cache: { raw: string | null; pins: string[] } = { raw: null, pins: [] };
const EMPTY: string[] = [];

function read(): string[] {
  const raw = readString(TOOLBOX_PINS_KEY);
  if (raw !== cache.raw) cache = { raw, pins: parseToolPins(readJson<unknown>(TOOLBOX_PINS_KEY, [])) };
  return cache.pins;
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  const onStorage = (event: StorageEvent) => {
    if (event.key === TOOLBOX_PINS_KEY) listener();
  };
  window.addEventListener('storage', onStorage);
  return () => {
    listeners.delete(listener);
    window.removeEventListener('storage', onStorage);
  };
}

export function usePinnedTools(): { pins: string[]; toggle: (slug: string) => void } {
  const pins = useSyncExternalStore(subscribe, read, () => EMPTY);
  const toggle = useCallback((slug: string) => {
    writeJson(TOOLBOX_PINS_KEY, toggleToolPin(read(), slug));
    for (const listener of listeners) listener();
  }, []);
  return { pins, toggle };
}
