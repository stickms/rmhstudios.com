/**
 * The games Store front as pure rules: tag counts, search and tag filtering, and ranking
 * what to feature from play and ratings. No I/O, client-safe. Nothing here costs money:
 * the Store is for discovery.
 */

export type StoreItem = {
  id: string;
  title: string;
  description: string;
  tags: string[];
  kind: 'game' | 'app';
};

/** A rating counts toward featuring only with at least this many reviews. */
export const MIN_REVIEWS_TO_RANK = 3;

export function tagCounts(items: readonly StoreItem[]): {
  tag: string;
  count: number;
}[] {
  const byLower = new Map<
    string,
    {
      tag: string;
      titles: Set<string>;
    }
  >();
  for (const it of items) {
    for (const raw of it.tags) {
      const k = raw.toLowerCase();
      const entry = byLower.get(k) ?? {
        tag: raw,
        titles: new Set<string>(),
      };
      entry.titles.add(it.id);
      byLower.set(k, entry);
    }
  }
  return [...byLower.values()]
    .map((e) => ({
      tag: e.tag,
      count: e.titles.size,
    }))
    .sort((a, b) => b.count - a.count || a.tag.localeCompare(b.tag));
}

export function filterStore(
  items: readonly StoreItem[],
  q: {
    tag?: string;
    q?: string;
  },
): StoreItem[] {
  const tag = q.tag?.trim().toLowerCase();
  const text = q.q?.trim().toLowerCase();
  return items.filter((it) => {
    if (tag && !it.tags.some((t) => t.toLowerCase() === tag)) return false;
    if (text) {
      const hay = `${it.title} ${it.description} ${it.tags.join(' ')}`.toLowerCase();
      if (!hay.includes(text)) return false;
    }
    return true;
  });
}

/**
 * What to feature: most-played first (players over the last two weeks), nudged up by a
 * strong rating; titles with no signal follow in catalog order. Stable and repeat-free.
 */
export function rankFeatured(
  items: readonly StoreItem[],
  signal: {
    players: ReadonlyMap<string, number>;
    ratings: ReadonlyMap<
      string,
      {
        average: number;
        count: number;
      }
    >;
  },
  limit = 5,
): StoreItem[] {
  const score = (it: StoreItem) => {
    const players = signal.players.get(it.id) ?? 0;
    const r = signal.ratings.get(it.id);
    const rating = r && r.count >= MIN_REVIEWS_TO_RANK ? r.average : 0;
    return players + rating * 2;
  };
  return items
    .map((it, order) => ({
      it,
      order,
      s: score(it),
    }))
    .sort((a, b) => b.s - a.s || a.order - b.order)
    .slice(0, limit)
    .map((x) => x.it);
}

/**
 * "More like this": the titles that share tags with one, best match first. A tag few titles carry says more than one
 * that many do, so each shared tag counts for one over the number of titles that have it; "Beta" is a state, not a kind,
 * and counts for nothing. Titles that share no tag are left out.
 */
export function moreLikeThis(items: readonly StoreItem[], id: string, limit = 8): StoreItem[] {
  const self = items.find((it) => it.id === id);
  if (!self) return [];
  const count = new Map(tagCounts(items).map((t) => [t.tag.toLowerCase(), t.count]));
  const tags = new Set(self.tags.map((t) => t.toLowerCase()).filter((t) => t !== 'beta'));
  const score = (it: StoreItem) =>
    it.tags.reduce((n, raw) => {
      const tag = raw.toLowerCase();
      return tags.has(tag) ? n + 1 / (count.get(tag) ?? 1) : n;
    }, 0);
  return items
    .filter((it) => it.id !== id)
    .map((it, order) => ({ it, order, s: score(it) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || a.order - b.order)
    .slice(0, limit)
    .map((x) => x.it);
}

/** The status a store page mentions ("Beta", "New"). "Playable" is what a reader already expects, so it is left out. */
export function storeStatus(status: string | undefined): string | null {
  return status && status !== 'Playable' ? status : null;
}
