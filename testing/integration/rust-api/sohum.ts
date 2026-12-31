import type { Case, Domain } from "./cases";

/** `member` has the alert on, `other` does not. */
const before: Case["before"] = async ({ db, ids }) => {
  await db.query(`delete from discord_watch_alert where "userId" = any($1)`, [
    [ids.member, ids.other, ids.admin, ids.banned],
  ]);
  await db.query(
    `insert into discord_watch_alert (id, "userId", "discordId") values ($1, $2, '169194892269060096'), ($3, $2, 'another')`,
    [`${ids.member}-watch`, ids.member, `${ids.member}-watch-other`],
  );
};

export const sohum: Domain = {
  name: "sohum",
  cases: [
    {
      endpoint: "GET /api/sohumtracker/alert",
      paths: ["/api/sohumtracker/alert"],
      before,
    },
    {
      endpoint: "POST /api/sohumtracker/alert",
      paths: ["/api/sohumtracker/alert"],
      bodies: [{ enabled: true }, { enabled: false }, { enabled: 1 }, {}, "x"],
      before,
      rows: ({ ids }) => [
        {
          text: `select "userId", "discordId", kind, "lastNotifiedAt" from discord_watch_alert where "userId" = any($1) order by 1, 2`,
          values: [[ids.member, ids.other, ids.admin, ids.banned]],
        },
      ],
    },
  ],
};
