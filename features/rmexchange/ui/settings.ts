/** The one screen setting: whether Esc asks before cancelling every open order in the symbol. */
import { useCallback, useSyncExternalStore } from 'react';

const KEY = 'rmexchange.escConfirm';
const listeners = new Set<() => void>();

function read(): boolean {
  try {
    return localStorage.getItem(KEY) !== 'off';
  } catch {
    return true;
  }
}

export function useEscConfirm(): [boolean, (on: boolean) => void] {
  const value = useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    read,
    () => true,
  );
  const set = useCallback((on: boolean) => {
    try {
      localStorage.setItem(KEY, on ? 'on' : 'off');
    } catch {
      // private mode: the setting lasts for the page only
    }
    for (const l of listeners) l();
  }, []);
  return [value, set];
}
