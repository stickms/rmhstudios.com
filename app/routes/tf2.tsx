/**
 * The palette shell shared by everything under `/tf2`: the menu, the game, the HUD editor, the loadout previewer and
 * the workshop. Every tool works signed out (drafts live in the browser); signing in adds cloud saving and sharing.
 */

import { createFileRoute, Outlet } from '@tanstack/react-router';
import { buildMeta } from '@/lib/seo';
import Tf2HudShell from '@/components/tf2-hud/Tf2HudShell';
import { TF2_MENU_META } from '@/lib/tf2-hud/menu-meta';
import tf2HudCss from '@/components/tf2-hud/tf2-hud.css?url';

export const Route = createFileRoute('/tf2')({
  // The family's own meta: a child without a head of its own (a private editor page) falls back to it.
  head: () => ({
    meta: buildMeta(TF2_MENU_META),
    links: [
      { rel: 'stylesheet', href: tf2HudCss },
      // The two faces the first paint is set in (headings, body), fetched with the document.
      ...['tf2build', 'tf2secondary'].map((f) => ({
        rel: 'preload',
        as: 'font',
        type: 'font/ttf',
        href: `/tf2-hud/fonts/${f}.ttf`,
        crossOrigin: 'anonymous' as const,
      })),
    ],
  }),
  component: () => (
    <Tf2HudShell>
      <Outlet />
    </Tf2HudShell>
  ),
});
