import { useSyncExternalStore } from 'react';
import { nightForNow } from './night-key';

const hear = (run: () => void): (() => void) => {
  addEventListener('rmh:appearance', run);
  return () => removeEventListener('rmh:appearance', run);
};

/** Whether this page is in Night because something darkens light pages here (./overpaint.ts), whatever is saved. */
export const useNight = (): boolean => useSyncExternalStore(hear, nightForNow, () => false);
