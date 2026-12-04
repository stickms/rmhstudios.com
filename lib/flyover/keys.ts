/**
 * The stored setting's key, alone in a module of its own. The critical path (`lib/appearance/prefs.ts`) reads its name, and
 * importing it from `constants.ts` would pull that whole table (shared with the lazy engine chunks, so the bundler places
 * it in the entry chunk) onto every page. Keep this file to keys the critical path reads.
 */
/** 03: the stored setting, `'off'` or absent for On (O-16-2). `lib/appearance/prefs.ts` re-exports it. */
export const FLYOVER_KEY = 'rmh-flyover';
