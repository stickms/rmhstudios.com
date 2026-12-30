import { readString, writeString } from '@/lib/core/persist';

/**
 * Until when this device shows Night although the reader's saved choice is another (lib/appearance/overpaint.ts), as a
 * time in ms. Below zero: until when a choice made by hand stands although something repaints the page. It says nothing
 * about the choice itself, which stays in `rmh-style` and `rmh-user-theme`.
 */
export const NIGHT_KEY = 'rmh-appearance-night';
/** A day: an extension that is gone again gives the reader their own choice back by tomorrow. */
export const NIGHT_FOR = 864e5;

export const nightForNow = (): boolean => Number(readString(NIGHT_KEY)) > Date.now();

/** The reader picked an edition or a theme: it is shown, whatever else is at work on the page. */
export function setByHand(): void {
  const was = nightForNow();
  writeString(NIGHT_KEY, String(-Date.now() - NIGHT_FOR));
  // What is shown changes, though the saved choice may be the same.
  if (was) dispatchEvent(new Event('rmh:appearance'));
}
