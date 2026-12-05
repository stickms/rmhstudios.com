import { lazyRouteComponent } from '@tanstack/react-router';
import type * as SettingsPendingModule from './SettingsPending';

/**
 * The settings routes' pendingComponents, through one shared import. A route module sits in the entry chunk (its
 * pendingComponent is not split out of it), and Vite gives every `import()` written there its own preload wrapper and
 * dependency list, about 0.2 KB each; the eight settings routes naming the same module share this one instead.
 */
const load = () => import('./SettingsPending');

/** Generic in the export, so each route's pendingComponent keeps that export's own props type. */
export function settingsPending<K extends keyof typeof SettingsPendingModule>(name: K) {
  return lazyRouteComponent(load, name);
}
