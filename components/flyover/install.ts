/**
 * The flyover (docs/flyover.md) is a stylesheet: the browser drives every row's tilt from the scroll position, so no
 * script moves a row. (Its 3D decoration is drawn by `./canvas/stage.ts`, which the canvases load themselves.) This
 * module brings the sheet in with the router (so it is in the site's CSS from the first paint, with no flash of flat
 * rows) and clears the page toggle's one-page override on a navigation to another page. `app/router.tsx` calls
 * `installFlyover(router)` once, in the browser.
 */
import { setFlyoverPageOff } from '@/lib/flyover/page-toggle';
import './flyover.css';

export interface FlyoverRouterLike {
  subscribe: (event: 'onResolved', fn: (e: { pathChanged?: boolean }) => void) => unknown;
}

export function installFlyover(router: FlyoverRouterLike): void {
  router.subscribe('onResolved', (e) => {
    // A search-param change is the same page: the override stands. Another page starts from the stored setting.
    if (e.pathChanged !== false) setFlyoverPageOff(false);
  });
}
