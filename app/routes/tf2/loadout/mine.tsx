/**
 * The signed-in user's saved loadouts.
 */

import { createFileRoute } from '@tanstack/react-router';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import Tf2LoadoutMine from '@/components/tf2-hud/loadout/Tf2LoadoutMine';

export const Route = createFileRoute('/tf2/loadout/mine')({
  head: () => ({ meta: [{ title: 'My TF2 loadouts | RMH Studios' }, { name: 'description', content: 'The Team Fortress 2 loadouts you saved, ready to open again in 3D.' }, { name: 'robots', content: 'noindex' }] }),
  component: () => (
    <GameErrorBoundary gameName="TF2 Loadout Previewer">
      <Tf2LoadoutMine />
    </GameErrorBoundary>
  ),
});
