/**
 * The store's category tiles: which tags are worth a tile and whose art each one wears. Pure and client-safe, so the
 * pending page draws the same tiles as the loaded one.
 */
import { tagCounts, type StoreItem } from '@/lib/games/store';

/** Release-state and platform labels: true of many titles, but nobody browses by them. */
const NOT_A_CATEGORY = new Set(['beta', 'new', 'discord', '3d', 'fast-paced']);

export type StoreCategory = {
  tag: string;
  count: number;
  /** The title whose banner stands behind the tile. */
  artId: string;
};

/** The most common tags, each with art from a title that has it, and no title's art used twice while others are free. */
export function storeCategories(items: readonly StoreItem[], limit = 12): StoreCategory[] {
  const used = new Set<string>();
  const out: StoreCategory[] = [];
  for (const { tag, count } of tagCounts(items)) {
    if (out.length >= limit) break;
    if (NOT_A_CATEGORY.has(tag.toLowerCase())) continue;
    const having = items.filter((it) => it.tags.some((t) => t.toLowerCase() === tag.toLowerCase()));
    const art = having.find((it) => !used.has(it.id)) ?? having[0];
    if (!art) continue;
    used.add(art.id);
    out.push({ tag, count, artId: art.id });
  }
  return out;
}
