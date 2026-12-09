import { lazyRouteComponent } from '@tanstack/react-router';

/**
 * The pendingComponent of a child route whose layout route draws the page's title and tab strip (`/create`'s tabs):
 * rows only, under the layout that stays on screen (`HeldBodyPending`). One shared import for every such route, from
 * the module the router's default pending view already lives in.
 */
export const heldBodyPending = lazyRouteComponent(() => import('./RoutePending'), 'HeldBodyPending');
