import { lazyRouteComponent } from '@tanstack/react-router';
import type * as StudyPendingModule from './StudyPending';

/**
 * The study routes' pendingComponents, through one shared import (as `settingsPending` does): a route module sits in
 * the entry chunk, and each `import()` written there carries its own preload wrapper.
 *
 * A pending view must never suspend. If it does, the suspension falls through to the root route's default pending
 * view, which is outside the shell: the sidebar and margin vanish behind a blank page with one ring, and the page then
 * comes back from 40% twice. Hover, focus and touchstart preload a route's chunks, but `router.navigate` from code, the
 * command palette and redirects do not, so `getRouter()` loads these at startup with the router's own pending view
 * (`preloadStudyPending`). Each name maps to one component, so the instance a route renders is the one that was loaded.
 */
const load = () => import('./StudyPending');

const views = {
  StudyDecksPending: lazyRouteComponent(load, 'StudyDecksPending'),
  StudyBrowsePending: lazyRouteComponent(load, 'StudyBrowsePending'),
  StudyStatsPending: lazyRouteComponent(load, 'StudyStatsPending'),
} satisfies Record<keyof typeof StudyPendingModule, unknown>;

export function studyPending<K extends keyof typeof views>(name: K): (typeof views)[K] {
  return views[name];
}

/** Loads every study pending view, so none of them can suspend when a slow navigation first draws it. */
export function preloadStudyPending(): Promise<unknown> {
  return Promise.all(Object.values(views).map((view) => view.preload?.()));
}
