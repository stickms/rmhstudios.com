import type { Domain, World } from './cases';
import { people, put } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-fc-${name}`;

export const feedControls: Domain = {
  name: 'feed_controls',
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(
      db,
      Array.from({ length: 56 }, (_, i) => ({
        id: at(`p${i}`),
        name: `Fcq ${i % 7} ${i % 2 ? 'É' : 'e'}`,
        // Handles that sort otherwise by their bytes than as words.
        handle: `${i % 3 ? 'Fcq' : 'fcq'}${i % 5 ? '_' : ''}${i}x${ids.member.toLowerCase().slice(-6)}`,
        followerCount: i,
        deletionScheduledAt: i === 7 ? new Date() : null,
      })),
    );
    await put(db, 'user_block', [{ id: at('b'), blockerId: at('p2'), blockedId: ids.member }]);
    await put(db, 'follow', [
      { id: at('f1'), followerId: ids.member, followingId: at('p4') },
      { id: at('f2'), followerId: at('p4'), followingId: ids.member },
      { id: at('f3'), followerId: ids.member, followingId: at('p5') },
      { id: at('f4'), followerId: at('p6'), followingId: ids.member },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/feed/mention-search',
      fresh: true,
      paths: ['', '?q=', '?q=fcq', '?q=%40FCQ', '?q=fcq%203', '?q=%C3%89', '?q=_', '?q=%25', '?q=nothing-like-it'].map(
        (query) => `/api/feed/mention-search${query}`,
      ),
    },
  ],
};
