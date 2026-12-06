/**
 * RMHbox — the history display lookup with EVERY registration loaded: the ones in
 * `lib/rmhbox/history-display-registrations.ts` and the ones that live beside their minigame's components (a lib
 * module may not import another component: `lint-baseline/boundaries.json` only lets that count fall).
 *
 * The history route imports `getHistoryDisplay` from here and calls it in its component, so these registrations ride
 * in that route's component chunk, the same way `lib/rmhbox/history-display.ts` keeps lib's there. A registration
 * called at the top of the route module would stay in the route definition, which `routeTree.gen.ts` imports
 * statically into the entry every page loads.
 */

import { getHistoryDisplay } from '@/lib/rmhbox/history-display';
import { registerCursorCurlingHistory } from './cursor-curling/history-registration';

registerCursorCurlingHistory();

export { getHistoryDisplay };
export type { GameLog } from '@/lib/rmhbox/history-display';
