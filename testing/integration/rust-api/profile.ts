import type { Domain } from './cases';
import { put } from './rows';

export const profile: Domain = {
  name: 'profile',
  async seed({ db, ids }) {
    // One that takes several steps, one that is a secret and found, one that is a secret and begun.
    const { ACHIEVEMENTS } = await import('@/lib/achievements/catalog');
    const secret = ACHIEVEMENTS.filter((one) => one.secret).map((one) => one.id);
    const long = ACHIEVEMENTS.filter((one) => one.target > 5).map((one) => one.id);
    const row = (achievementId: string, progress: number, unlockedAt: Date | null) => ({
      id: `${ids.member}-${achievementId}`,
      userId: ids.member,
      achievementId,
      progress,
      unlockedAt,
      updatedAt: new Date(),
    });
    await put(db, 'user_achievement', [
      row(long[0]!, 3, null),
      row(long[1]!, 1_000_000, new Date(1234567890123)),
      row(secret[0]!, 1, new Date(0)),
      row(secret[1]!, 1, null),
      row('gone.from-the-catalog', 1, new Date(0)),
    ]);
    const handle = `h_${ids.member.toLowerCase()}`;
    await db.query('update "user" set handle = $2 where id = $1', [ids.member, handle]);
    return { handle };
  },
  cases: [
    {
      endpoint: 'GET /api/achievements/$userId',
      paths: ({ ids, seeded }) => [
        `/api/achievements/${ids.member}`,
        `/api/achievements/${seeded.handle}`,
        `/api/achievements/${ids.other}`,
        '/api/achievements/nobody-at-all',
      ],
    },
  ],
};
