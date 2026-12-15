/**
 * The tracker's route loaders, loaded on demand (`await import(...)` in app/routes/deadlock/): a route module's
 * top-level imports land in the shared entry every page of the site downloads (check-bundle-budget), and the contract
 * and query options are only needed once a /deadlock page is opened.
 */
import type { QueryClient } from '@tanstack/react-query';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { DEFAULT_META_FILTERS } from '@features/deadlock/engine/meta';
import { assetsQuery, heroesQuery, memberBuildQuery, patchesQuery, stackQuery } from './queries';

/** The stack page: the overview and the picture list, together. */
export async function loadStack(queryClient: QueryClient): Promise<void> {
  await Promise.all([prefetchRouteQuery(queryClient, stackQuery()), prefetchRouteQuery(queryClient, assetsQuery())]);
}

/**
 * A player or match page: only the picture list is awaited. Reading an account off the stack is live and can take
 * seconds, so the page renders its loading state at once and fills in.
 */
export async function loadAssets(queryClient: QueryClient): Promise<void> {
  await prefetchRouteQuery(queryClient, assetsQuery());
}

/**
 * Wait for `work` on the server for at most `ms`, so a page whose upstream read is slow still answers quickly (the
 * page then fills in on the client); in the browser, start it and move on.
 */
async function within(work: Promise<unknown>, ms: number): Promise<void> {
  if (typeof window !== 'undefined') return;
  let timer: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([work, new Promise((r) => (timer = setTimeout(r, ms)))]);
  clearTimeout(timer);
}

/** A global page: the picture list, and on the server the default figures when they come back quickly. */
export async function loadMeta(queryClient: QueryClient, pathname: string): Promise<void> {
  await prefetchRouteQuery(queryClient, assetsQuery());
  if (/\/deadlock\/heroes\/?$/.test(pathname)) {
    await within(prefetchRouteQuery(queryClient, heroesQuery(DEFAULT_META_FILTERS)), 2500);
  } else if (pathname.endsWith('/patches')) {
    await within(prefetchRouteQuery(queryClient, patchesQuery()), 2500);
  }
}

/** A hero's page: the picture list, and the hero's name for its title (undefined for an id the game lacks). */
export async function loadHero(queryClient: QueryClient, heroId: string): Promise<{ name: string } | undefined> {
  await prefetchRouteQuery(queryClient, assetsQuery());
  const name = queryClient.getQueryData(assetsQuery().queryKey)?.heroes[Number(heroId)]?.name;
  return name ? { name } : undefined;
}

/** What a member build's page head needs: its name, hero and who may see it. */
export interface MemberBuildHead {
  name: string;
  hero: string;
  ownerName: string;
  shared: boolean;
}

/**
 * A member build's page: the picture list, and the build as the reader may see it (the server reads it with the page
 * request's cookie, so an owner's private build has its title too). A build the reader may not see leaves the head
 * generic and the page says so.
 */
export async function loadMemberBuild(queryClient: QueryClient, slug: string): Promise<MemberBuildHead | undefined> {
  await prefetchRouteQuery(queryClient, assetsQuery());
  if (!/^[a-z0-9]{6,16}$/.test(slug)) return undefined;
  // A database read, quick on both sides: awaited, so a client navigation gets the title too.
  await prefetchRouteQuery(queryClient, memberBuildQuery(slug));
  const build = queryClient.getQueryData(memberBuildQuery(slug).queryKey);
  if (!build) return undefined;
  const hero = queryClient.getQueryData(assetsQuery().queryKey)?.heroes[build.heroId]?.name ?? 'Deadlock';
  return {
    name: build.name,
    hero,
    ownerName: build.owner.name,
    shared: build.visibility === 'PUBLIC' && !build.removed,
  };
}
