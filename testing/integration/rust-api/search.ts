import type { Domain } from './cases';
import { ago, put } from './rows';

export const search: Domain = {
  name: 'search',
  async seed({ db, ids }) {
    const feed = (n: number, more: Record<string, unknown> = {}) => ({
      id: `${ids.member}-s${n}`,
      ownerId: ids.member,
      kind: 'search',
      name: `Search ${n}`,
      query: `stripes from:@x "${n}"`,
      types: n % 2 ? ['people', 'posts'] : [],
      notify: n % 3 === 0,
      createdAt: ago((n >> 1) * 60_000),
      updatedAt: new Date(),
      ...more,
    });
    await put(db, 'custom_feed', [
      feed(0, { query: null, types: null }),
      ...Array.from({ length: 27 }, (_, n) => feed(n + 1)),
      feed(90, { kind: 'feed', createdAt: ago(0) }),
      feed(91, { ownerId: ids.admin }),
    ]);
    return {};
  },
  cases: [{ endpoint: 'GET /api/search/saved', paths: ['/api/search/saved'] }],
};
