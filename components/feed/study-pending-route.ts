import { lazyRouteComponent } from '@tanstack/react-router';
import type * as StudyPendingModule from './StudyPending';

/**
 * The study routes' pendingComponents, through one shared import (as `settingsPending` does): a route module sits in
 * the entry chunk, and each `import()` written there carries its own preload wrapper.
 */
const load = () => import('./StudyPending');

export function studyPending<K extends keyof typeof StudyPendingModule>(name: K) {
  return lazyRouteComponent(load, name);
}
