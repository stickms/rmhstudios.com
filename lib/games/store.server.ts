/** Data for the games Store front and "Players also played". */

import { prisma } from '@/lib/prisma.server';
import { listCuratedBuilds, type CuratedBuild } from '@/lib/builds/curated';
import { getRatingAggs } from '@/lib/games/meta.server';
import { trendingTitles } from '@/lib/games/trending.server';
import {
  MIN_REVIEWS_TO_RANK,
  filterStore,
  moreLikeThis,
  rankFeatured,
  storeStatus,
  tagCounts,
  type StoreItem,
} from '@/lib/games/store';
import { ACHIEVEMENTS } from '@/lib/achievements/catalog';
import { achievementsForTitle } from '@/lib/games/achievement-groups';
import { STORE_PAGES } from '@/lib/games/store-pages.server';
import { storeShots } from '@/lib/games/store-shots.server';
import type { AlsoPlayed, StoreCard, StoreData, StoreTitle } from '@/lib/games/store-types';

function toItem(b: CuratedBuild): StoreItem {
  return { id: b.id, title: b.title, description: b.description, tags: b.tags, kind: b.kind };
}

function toCard(b: CuratedBuild, players: number, rating: { average: number; count: number } | undefined): StoreCard {
  return {
    ...toItem(b),
    thumbnailUrl: b.thumbnailUrl,
    bannerUrl: b.bannerUrl,
    logoUrl: b.logoUrl ?? null,
    hue: b.hue,
    href: b.href,
    players,
    rating: rating && rating.count > 0 ? { average: rating.average, count: rating.count } : null,
  };
}

export async function getStore(q: { tag?: string; q?: string }): Promise<StoreData> {
  const builds = listCuratedBuilds();
  const items: StoreItem[] = builds.map(toItem);
  const [trend, ratings] = await Promise.all([
    trendingTitles(),
    getRatingAggs(builds.filter((b) => b.kind === 'game').map((b) => b.id)),
  ]);
  const players = new Map(trend.map((t) => [t.gameId, t.players]));
  const rated = new Map(Object.entries(ratings).filter(([, r]) => r.count > 0));

  const byId = new Map(builds.map((b) => [b.id, b]));
  // One card object per title: the shelves share them, and the loader's serializer writes a shared object once.
  const cards = new Map<string, StoreCard>();
  const card = (it: StoreItem): StoreCard => {
    const known = cards.get(it.id);
    if (known) return known;
    const made = toCard(byId.get(it.id)!, players.get(it.id) ?? 0, rated.get(it.id));
    cards.set(it.id, made);
    return made;
  };
  const shelf = (kind: StoreItem['kind']) =>
    items
      .filter((i) => i.kind === kind)
      .sort((a, b) => (players.get(b.id) ?? 0) - (players.get(a.id) ?? 0) || a.title.localeCompare(b.title))
      .map(card);

  const featured = rankFeatured(items, { players, ratings: rated }, 12).map(card);
  const trending = items
    .filter((i) => (players.get(i.id) ?? 0) > 0)
    .sort((a, b) => (trend.findIndex((t) => t.gameId === a.id) - trend.findIndex((t) => t.gameId === b.id)))
    .slice(0, 12)
    .map(card);
  const topRated = items
    .filter((i) => (rated.get(i.id)?.count ?? 0) >= MIN_REVIEWS_TO_RANK)
    .sort((a, b) => (rated.get(b.id)?.average ?? 0) - (rated.get(a.id)?.average ?? 0))
    .slice(0, 12)
    .map(card);
  const searching = !!(q.tag?.trim() || q.q?.trim());

  return {
    featured,
    trending,
    topRated,
    games: shelf('game'),
    apps: shelf('app'),
    tags: tagCounts(items).slice(0, 30),
    results: searching ? filterStore(items, q).map(card) : null,
    tag: q.tag?.trim() || null,
    q: q.q?.trim() || null,
  };
}

/** One title's store page; null for a title the Store does not list. */
export async function getStoreTitle(id: string): Promise<StoreTitle | null> {
  const builds = listCuratedBuilds();
  const build = builds.find((b) => b.id === id);
  if (!build) return null;
  const byId = new Map(builds.map((b) => [b.id, b]));
  const similar = moreLikeThis(builds.map(toItem), id).map((it) => byId.get(it.id)!);
  const shown = [build, ...similar];
  const [trend, ratings, alsoPlayed] = await Promise.all([
    trendingTitles(),
    getRatingAggs(shown.filter((b) => b.kind === 'game').map((b) => b.id)),
    getAlsoPlayed(id),
  ]);
  const players = new Map(trend.map((t) => [t.gameId, t.players]));
  const [card, ...rest] = shown.map((b) => toCard(b, players.get(b.id) ?? 0, ratings[b.id]));
  return {
    card: card!,
    longDescription: build.longDescription || build.description,
    status: storeStatus(build.status),
    shots: storeShots(id),
    copy: Object.hasOwn(STORE_PAGES, id) ? STORE_PAGES[id]! : null,
    achievements: achievementsForTitle(
      id,
      ACHIEVEMENTS.filter((a) => !a.secret),
    ).map((a) => ({ id: a.id, name: a.name, tier: a.tier, target: a.target })),
    similar: rest,
    alsoPlayed,
  };
}

/**
 * Titles that people who play this one also play. Counts only players whose setting is
 * `public`, and returns only totals, so it cannot reveal who played what.
 */
export async function getAlsoPlayed(gameId: string, limit = 6): Promise<AlsoPlayed[]> {
  const fans = await prisma.gamePlaytime.findMany({
    where: { gameId, user: { playtimePrivacy: 'public' } },
    orderBy: { totalSeconds: 'desc' },
    take: 500,
    select: { userId: true },
  });
  if (fans.length === 0) return [];
  const others = await prisma.gamePlaytime.groupBy({
    by: ['gameId'],
    where: { userId: { in: fans.map((f) => f.userId) }, gameId: { not: gameId } },
    _count: { userId: true },
    orderBy: { _count: { userId: 'desc' } },
    take: limit * 2,
  });
  const titles = new Map(listCuratedBuilds().map((b) => [b.id, b]));
  return others.flatMap((o): AlsoPlayed[] => {
    const t = titles.get(o.gameId);
    return t ? [{ id: t.id, title: t.title, thumbnailUrl: t.thumbnailUrl, hue: t.hue, players: o._count.userId }] : [];
  }).slice(0, limit);
}
