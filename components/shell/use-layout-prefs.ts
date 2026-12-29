import { useEffect } from 'react';
import { useLoaderData } from '@tanstack/react-router';

import { useSession } from '@/components/Providers';
import type { SidebarPref } from '@/lib/home-widgets';
import { useLayoutStore } from '@/stores/layoutStore';

type LayoutSeed = { sidebar: SidebarPref; toolPins: string[] } | null;

/**
 * Loads the viewer's layout (stores/layoutStore.ts) once the session is known, and returns the account's copy that the
 * root loader sent with the page. Until the store has hydrated, a reader draws from that copy instead of the defaults,
 * so the server render and the first client paint already show the member's sidebar and Toolbox pins and nothing moves
 * after load. Signed out there is no copy: the store reads this device's storage after load.
 *
 * Every reader of the layout calls this, so whichever mounts first hydrates the store the same way.
 */
export function useLayoutPrefs(): LayoutSeed {
  const { data: session, isPending } = useSession();
  const seed = useLoaderData({ from: '__root__', select: (d) => (d.layoutSeed as LayoutSeed | undefined) ?? null });
  const signedIn = Boolean(session);
  useEffect(() => {
    if (isPending) return;
    useLayoutStore.getState().hydrate({ remote: signedIn, seed: signedIn ? seed : null });
  }, [isPending, signedIn, seed]);
  return signedIn ? seed : null;
}

/** The viewer's arrangement of the places (Settings → Layout): the copy sent with the page until the store has read theirs. */
export function useSidebarArrangement(): SidebarPref {
  const seed = useLayoutPrefs();
  const hydrated = useLayoutStore((s) => s.hydrated);
  const stored = useLayoutStore((s) => s.sidebar);
  return hydrated || !seed ? stored : seed.sidebar;
}
