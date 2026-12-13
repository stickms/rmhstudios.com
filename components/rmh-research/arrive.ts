/**
 * Content that replaces a skeleton fades in (docs/design-language.md section 7). This is the microsite's port of
 * `useArrival` from `components/ui/arrive.tsx`, which it may not import (`independence.test.ts` keeps it clear of the
 * site's components): the same decision, made the same way on the server and in the browser so hydration matches.
 * The class is `rr-arrive`, drawn by rmh-research.css; the Still motion setting turns it off with every other
 * animation on the microsite.
 */
import { useState } from 'react';

export const ARRIVE_CLASS = 'rr-arrive';

/**
 * The arrival class for the root of content that may be waited for: returned only once `ready` turns true after a
 * render where it was false, so content that is there on the first render (server rendered, cached) does not fade.
 */
export function useArrival(ready: boolean): string {
  const [waited, setWaited] = useState(!ready);
  if (!ready && !waited) setWaited(true);
  return ready && waited ? ARRIVE_CLASS : '';
}
