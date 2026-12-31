import type { Domain } from './cases';

export const referrals: Domain = {
  name: 'referrals',
  cases: [
    {
      endpoint: 'GET /api/referrals/me',
      paths: ['/api/referrals/me'],
      // The admin has no code yet, and each server makes one of its own.
      async before({ db, ids }) {
        await db.query(
          `update "user" set "referralCode" = case when id = $1 then null else 'code' || md5(id) end where id = any($2)`,
          [ids.admin, Object.values(ids)],
        );
        await db.query(`update "user" set "referralCode" = left("referralCode", 8) where id = any($1)`, [
          Object.values(ids),
        ]);
      },
      unstable: ['code', 'url'],
      rows: ({ ids }) => [
        {
          text: 'select id, length("referralCode") from "user" where id = any($1) order by id',
          values: [Object.values(ids)],
        },
      ],
    },
    {
      endpoint: 'POST /api/referrals/claim',
      paths: ['/api/referrals/claim'],
      bodies: [
        { code: 'PWCODE22' },
        { code: 'nothing2' },
        { code: 'abc' },
        { code: 'a'.repeat(33) },
        { code: 'ab-cd' },
        {},
      ],
      // The other invites. The member has just signed up, the admin long ago.
      async before({ db, ids }) {
        await db.query('delete from referral where "refereeId" = any($1)', [Object.values(ids)]);
        await db.query(`update "user" set "referralCode" = null where "referralCode" = 'pwcode22' and id <> $1`, [
          ids.other,
        ]);
        await db.query(`update "user" set "referralCode" = 'pwcode22' where id = $1`, [ids.other]);
        await db.query(`update "user" set "createdAt" = now() where id = $1`, [ids.member]);
        await db.query(`update "user" set "createdAt" = '2020-01-01' where id = $1`, [ids.admin]);
      },
      rows: ({ ids }) => [
        {
          text: 'select "referrerId", "refereeId", code, "rewardedAt" from referral where "refereeId" = any($1) order by 2',
          values: [Object.values(ids)],
        },
      ],
    },
  ],
};
