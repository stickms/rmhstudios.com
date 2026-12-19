import { cachedNullable } from '@/lib/cached.server';
import { parseLayoutPref, type SidebarPref } from '@/lib/home-widgets';
import { prisma } from '@/lib/prisma.server';
import { parseToolPins } from '@/lib/toolbox/pins';

/**
 * The account's sidebar arrangement and pinned Toolbox tools, sent with the page by the root loader
 * (app/routes/__root.tsx) so the server draws the sidebar as the member left it. Without it the page was drawn with
 * the default sidebar and switched to theirs after load, which moved every link (owner, 2026-12-18: "the left sidebar
 * has a layout shift as it loads").
 */
export interface LayoutSeed {
  sidebar: SidebarPref;
  toolPins: string[];
}

/** Cache key for the seed row; the layout PUT (lib/preferences/api/preferences.layout.server.ts) drops it. */
export const layoutSeedKey = (userId: string) => `layout:seed:${userId}`;

/** The member's saved layout, or null when they never saved one (the default sidebar, no pins). Throws on DB failure. */
export async function loadLayoutSeed(userId: string): Promise<LayoutSeed | null> {
  const row = await cachedNullable(layoutSeedKey(userId), 300_000, () =>
    prisma.layoutPreference.findUnique({
      where: { userId },
      select: { sidebar: true, toolPins: true },
    }),
  );
  if (!row) return null;
  const pref = parseLayoutPref(row);
  return { sidebar: pref.sidebar, toolPins: parseToolPins(pref.toolPins) };
}
