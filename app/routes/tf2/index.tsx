/**
 * The Team Fortress 2 menu — the menu that leads to the HUD editor, the loadout previewer and the workshop.
 */

import { createFileRoute } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { TF2_MENU_META } from '@/lib/tf2-hud/menu-meta';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import Tf2HubLanding from '@/components/tf2-hud/Tf2HubLanding';

export const Route = createFileRoute('/tf2/')({
  head: () => ({
    meta: buildMeta(TF2_MENU_META),
    links: [buildCanonical(TF2_MENU_META.path)],
  }),
  component: () => (
    <GameErrorBoundary gameName="Team Fortress 2">
      <Tf2HubLanding />
    </GameErrorBoundary>
  ),
});
