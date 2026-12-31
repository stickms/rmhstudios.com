import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-x-${name}`;

/** Whose pages are asked about, one for each setting of the follow lists, and the five readers. */
const profiles = (world: World) => [
  world.ids.member,
  world.ids.other,
  ...["open", "mutuals", "mine", "strange", "blocks"].map((name) =>
    id(world, name),
  ),
  `${id(world, "open")}H`,
  "nothing",
];

/** `other` has done every step of the checklist and claimed nothing. */
async function ready(world: World) {
  const { db, ids } = world;
  const who = [ids.other];
  // Another domain's rows can finish these steps for any of them, and what Node paid Rust would find paid.
  const all = [Object.values(ids)];
  await db.query('delete from notification where "userId" = any($1) and preview like \'%checklist%\'', all);
  await db.query('delete from coin_transaction where "recipientId" = any($1) and "entityType" like \'onboarding%\'', all);
  await db.query(
    `insert into rmheet (id, "userId", content, "updatedAt") values ($1, $2, 'x', now()) on conflict do nothing`,
    [id(world, "ob-post"), ids.other],
  );
  for (const name of ["open", "mutuals", "mine"])
    await db.query(
      `insert into follow (id, "followerId", "followingId") values ($1, $2, $3) on conflict do nothing`,
      [id(world, `ob-${name}`), ids.other, id(world, name)],
    );
  await db.query(
    `insert into streak ("userId", kind, "totalDays", "updatedAt") values ($1, 'daily', 1, now())
      on conflict ("userId", kind) do update set "totalDays" = 1`,
    who,
  );
  await db.query('delete from user_quest where "periodKey" = \'onboarding\' and "userId" = any($1)', all);
  await db.query(
    'update user_profile set "onboardingRewardedAt" = null, "firstWeekRewardedAt" = null where "userId" = any($1)',
    all,
  );
}

/** `open` takes endorsements and has two of one skill; `mine` does not. */
async function skills(world: World) {
  const { db, ids } = world;
  const open = id(world, "open");
  await db.query('delete from skill_endorsement where "targetId" = $1', [open]);
  await db.query(
    `insert into profile_layout ("userId", modules, "updatedAt") values ($1, $2, now())
      on conflict ("userId") do update set modules = $2`,
    [open, JSON.stringify([{ kind: "endorsements" }])],
  );
  await insert(db, "skill_endorsement", [
    { endorserId: ids.other, targetId: open, skill: "writing" },
    { endorserId: ids.admin, targetId: open, skill: "writing" },
    { endorserId: ids.member, targetId: open, skill: "teaching" },
  ]);
}

const entries = (world: World) => {
  const at = (name: string) => id(world, name);
  const entry = (
    name: string,
    ownerId: string,
    authorId: string,
    createdAt: Date,
    hiddenAt: Date | null = null,
  ) => ({
    id: at(name),
    ownerId,
    authorId,
    body: `${name} "hello" é 🐈`,
    createdAt,
    hiddenAt,
  });
  const tied = ago(3, "hour");
  return [
    ...Array.from({ length: 22 }, (_, i) =>
      entry(`e${i}`, at("open"), at("f1"), ago(1 + i, "day")),
    ),
    entry("t1", at("open"), at("f2"), tied),
    entry("t2", at("open"), at("f2"), tied),
    entry("hidden", at("open"), at("f2"), ago(1, "hour"), ago(0)),
    entry("mine", at("open"), world.ids.member, ago(2, "hour")),
    entry("on-me", world.ids.member, at("f1"), ago(2, "hour")),
    entry("closed", at("mine"), at("f1"), ago(2, "hour")),
  ];
};

async function resetBook(world: World) {
  const { db } = world;
  await db.query("delete from guestbook_entry where id like $1", [
    `${world.ids.member}-x-%`,
  ]);
  await insert(db, "guestbook_entry", entries(world));
  await db.query(
    `update user_profile set "guestbookMode" = 'off' where "userId" = any($1)`,
    [Object.values(world.ids)],
  );
  await db.query(
    `insert into user_profile (id, "userId", "guestbookMode", "updatedAt") values ($1, $2, 'following', now())
     on conflict ("userId") do update set "guestbookMode" = 'following'`,
    [id(world, "pm"), world.ids.member],
  );
}

const bookRows = (world: World) => [
  {
    text: 'select id, "hiddenAt" from guestbook_entry where id like $1 order by 1',
    values: [`${world.ids.member}-x-%`],
  },
  {
    text: 'select "userId", "guestbookMode" from user_profile where "userId" = any($1) order by 1',
    values: [Object.values(world.ids)],
  },
];

async function resetStatus(world: World) {
  await world.db.query(
    `update user_profile set "statusEmoji" = '🎮', "statusText" = 'before', "statusExpires" = null, "statusAuto" = true
     where "userId" = any($1)`,
    [Object.values(world.ids)],
  );
}

const statusRows = (world: World) => [
  {
    // When it ends is so long after the request, which the two answers are not asked at.
    text: `select "userId", "statusEmoji", "statusText", "statusAuto",
        round(extract(epoch from "statusExpires" - now() at time zone 'utc') / 600) as ends
      from user_profile where "userId" = any($1) order by 1`,
    values: [Object.values(world.ids)],
  },
];

export const profileExtras: Domain = {
  name: "profile-extras",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    const listed = Array.from({ length: 24 }, (_, i) => at(`f${i}`));
    await people(db, [
      { id: at("open"), name: "Open", handle: `${at("open")}H` },
      ...["mutuals", "mine", "strange", "blocks"].map((name) => ({
        id: at(name),
        name,
      })),
      ...listed.map((id, i) => ({
        id,
        name: i % 5 ? `Listed ${i} É` : null,
        isVerified: i % 3 === 0,
        image: i % 2 ? "/a.png" : null,
      })),
    ]);
    await insert(
      db,
      "user_profile",
      (
        [
          ["open", "everyone", "everyone"],
          ["mutuals", "mutuals", "off"],
          ["mine", "me", "off"],
          ["strange", "sometimes", "odd"],
          ["blocks", "everyone", "everyone"],
        ] as const
      ).map(([name, followListVisibility, guestbookMode]) => ({
        id: at(`p-${name}`),
        userId: at(name),
        followListVisibility,
        guestbookMode,
        updatedAt: new Date(),
      })),
    );
    const owners = ["open", "mutuals", "mine", "strange", "blocks"].map(at);
    await insert(db, "follow", [
      ...owners.flatMap((owner, o) =>
        listed.flatMap((other, i) => [
          // Two at a moment, which their ids then order.
          {
            id: at(`in${o}-${i}`),
            followerId: other,
            followingId: owner,
            createdAt: ago(i >> 1, "hour"),
          },
          {
            id: at(`out${o}-${i}`),
            followerId: owner,
            followingId: other,
            createdAt: ago(i >> 1, "hour"),
          },
        ]),
      ),
      {
        id: at("m1"),
        followerId: ids.member,
        followingId: at("mutuals"),
        createdAt: ago(50, "day"),
      },
      {
        id: at("m2"),
        followerId: at("mutuals"),
        followingId: ids.member,
        createdAt: ago(50, "day"),
      },
      {
        id: at("m3"),
        followerId: ids.member,
        followingId: at("f3"),
        createdAt: ago(50, "day"),
      },
    ]);
    await insert(db, "user_block", [
      { id: at("k1"), blockerId: at("blocks"), blockedId: ids.member },
      { id: at("k2"), blockerId: ids.other, blockedId: at("f1") },
      { id: at("k3"), blockerId: at("f2"), blockedId: ids.other },
    ]);
    await db.query(
      `update user_profile set "showLikes" = true where "userId" = any($1)`,
      [["open", "blocks"].map(at)],
    );
    const post = (
      name: string,
      userId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId,
      content: `${name} "liked" é`,
      createdAt: ago(9, "day"),
      updatedAt: new Date(),
      ...more,
    });
    const posts = [
      post("plain", at("f4")),
      post("gone", at("f4"), { deletedAt: new Date() }),
      post("secret", at("f4"), { audience: "PRIVATE" }),
      post("followers", at("f3"), { audience: "FOLLOWERS" }),
      post("priced", at("f4"), { unlockPrice: 5 }),
      post("over", at("f4"), { expiresAt: ago(1, "hour") }),
      post("blocked", at("f2")),
      post("quote", at("f5"), { originalId: at("plain") }),
      post("mine", ids.member, { audience: "PRIVATE" }),
    ];
    await insert(db, "rmheet", posts);
    await insert(
      db,
      "rmheet_like",
      ["open", "blocks"].flatMap((who) =>
        posts.map((liked, i) => ({
          id: at(`like-${who}-${i}`),
          rmheetId: liked.id,
          userId: at(who),
          createdAt: ago(i + 1, "hour"),
        })),
      ),
    );
    await resetBook(world);
    return {};
  },
  cases: [
    ...(["followers", "following"] as const).map((list) => ({
      endpoint: `GET /api/profile/$id/${list}`,
      paths: (world: World) => {
        const at = `/api/profile/${id(world, "open")}/${list}`;
        const edge = id(world, list === "followers" ? "in0-5" : "out0-5");
        return [
          ...profiles(world).map((who) => `/api/profile/${who}/${list}`),
          `${at}?limit=5`,
          `${at}?limit=0`,
          `${at}?limit=51`,
          `${at}?limit=x`,
          `${at}?limit=5&cursor=${ago(2, "hour").toISOString()}_${edge}`,
          `${at}?cursor=${ago(3, "hour").toISOString()}`,
          `${at}?cursor=${ago(3, "hour").toISOString()}_`,
          `${at}?cursor=_x`,
          `${at}?cursor=`,
        ];
      },
      nodes: (world: World) => [
        `/api/profile/${id(world, "open")}/${list}?cursor=yesterday`,
      ],
    })),
    {
      endpoint: "GET /api/profile/$id/likes",
      paths: (world) => {
        const at = `/api/profile/${id(world, "open")}/likes`;
        return [
          ...profiles(world).map((who) => `/api/profile/${who}/likes`),
          `${at}?limit=2`,
          `${at}?limit=2&cursor=${ago(3, "hour").toISOString()}`,
          `${at}?cursor=`,
        ];
      },
      nodes: (world) => [
        `/api/profile/${id(world, "open")}/likes?cursor=yesterday`,
      ],
    },
    { endpoint: "GET /api/profile/me", paths: ["/api/profile/me"] },
    { endpoint: "GET /api/profile/layout", paths: ["/api/profile/layout"] },
    {
      endpoint: "PUT /api/profile/layout",
      paths: ["/api/profile/layout"],
      bodies: [
        { modules: [] },
        {
          modules: [
            { kind: "about", config: { text: "é", other: 1 } },
            { kind: "about", config: {} },
            { kind: "stats" },
            {
              kind: "top-four",
              config: { items: [{ id: "a", kind: "game", more: 1 }] },
            },
            { kind: "made" },
            { kind: "counter", config: { a: 1 } },
          ],
          other: 1,
        },
        { modules: [{ kind: "about" }] },
        { modules: [{ kind: "stats", config: null }] },
        { modules: [{ kind: "nothing" }] },
        { modules: Array.from({ length: 13 }, () => ({ kind: "stats" })) },
        { modules: {} },
        {},
      ],
      before: async (world) => {
        await world.db.query(
          'delete from profile_layout where "userId" = any($1)',
          [Object.values(world.ids)],
        );
      },
      rows: (world) => [
        {
          text: 'select "userId", modules from profile_layout where "userId" = any($1) order by 1',
          values: [Object.values(world.ids)],
        },
      ],
    },
    {
      endpoint: "PUT /api/profile/status",
      paths: ["/api/profile/status"],
      bodies: [
        { emoji: " 🎧 ", text: " t ", expiresIn: "1h", auto: true },
        { text: "t", expiresIn: "30m" },
        { emoji: "x", expiresIn: "today" },
        { emoji: "  ", text: "", expiresIn: "1h" },
        { emoji: null, text: null, expiresIn: null },
        {},
        { emoji: "x".repeat(17) },
        { text: "x".repeat(81) },
        { expiresIn: "1d" },
        { auto: null },
      ],
      before: resetStatus,
      rows: statusRows,
    },
    {
      endpoint: "DELETE /api/profile/status",
      paths: ["/api/profile/status"],
      before: resetStatus,
      rows: statusRows,
    },
    {
      endpoint: "GET /api/profile/$id/guestbook",
      paths: (world) => {
        const at = `/api/profile/${id(world, "open")}/guestbook`;
        return [
          ...profiles(world).map((who) => `/api/profile/${who}/guestbook`),
          `${at}?cursor=${id(world, "t2")}`,
          `${at}?cursor=${id(world, "on-me")}`,
          `${at}?cursor=nothing`,
          `${at}?cursor=`,
          `${at}?cursor=${"x".repeat(65)}`,
        ];
      },
      before: resetBook,
    },
    {
      endpoint: "PATCH /api/profile/$id/guestbook",
      paths: (world) =>
        [world.ids.member, world.ids.other].map(
          (who) => `/api/profile/${who}/guestbook`,
        ),
      bodies: [{ mode: "everyone" }, { mode: "off" }, { mode: "odd" }, {}],
      before: resetBook,
      rows: bookRows,
    },
    {
      endpoint: "PATCH /api/profile/$id/guestbook/$entryId",
      paths: (world) => [
        `/api/profile/${world.ids.member}/guestbook/${id(world, "on-me")}`,
        `/api/profile/${world.ids.member}/guestbook/${id(world, "mine")}`,
        `/api/profile/${id(world, "open")}/guestbook/${id(world, "mine")}`,
        `/api/profile/${world.ids.member}/guestbook/nothing`,
      ],
      bodies: [{ hidden: true }, { hidden: false }, { hidden: "x" }, {}],
      before: resetBook,
      rows: bookRows,
    },
    {
      endpoint: "DELETE /api/profile/$id/guestbook/$entryId",
      paths: (world) =>
        ["mine", "on-me", "nothing"].map(
          (name) =>
            `/api/profile/${id(world, "open")}/guestbook/${id(world, name)}`,
        ),
      before: resetBook,
      rows: bookRows,
    },
    {
      endpoint: "DELETE /api/profile/$id/membership",
      paths: (world) =>
        [id(world, "open"), `${id(world, "open")}H`, "nothing"].map(
          (who) => `/api/profile/${who}/membership`,
        ),
      before: async (world) => {
        await insert(world.db, "creator_membership", [
          {
            id: id(world, "sub"),
            creatorId: id(world, "open"),
            supporterId: world.ids.member,
            priceCoins: 5,
            expiresAt: ago(-1, "day"),
          },
        ]);
      },
      rows: (world) => [
        {
          text: 'select "creatorId", "supporterId" from creator_membership where "creatorId" = $1 order by 2',
          values: [id(world, "open")],
        },
      ],
    },
    { endpoint: "GET /api/onboarding", paths: ["/api/onboarding"] },
    {
      endpoint: "GET /api/profile/$id/endorsements",
      paths: (world) =>
        [id(world, "open"), id(world, "mine"), "nothing"].map((who) => `/api/profile/${who}/endorsements`),
      before: skills,
    },
    {
      endpoint: "PUT /api/profile/$id/endorsements",
      paths: (world) =>
        [id(world, "open"), id(world, "mine"), world.ids.member, "nothing"].map(
          (who) => `/api/profile/${who}/endorsements`,
        ),
      bodies: [
        { skill: "writing", on: true },
        { skill: "teaching", on: false },
        { skill: "juggling", on: true },
        { skill: "writing" },
        {},
      ],
      before: skills,
      rows: (world) => [
        {
          text: 'select "endorserId", skill from skill_endorsement where "targetId" = $1 order by 1, 2',
          values: [id(world, "open")],
        },
      ],
    },
    {
      endpoint: "POST /api/onboarding",
      paths: ["/api/onboarding"],
      atOnce: true,
      before: ready,
      rows: (world) => [
        {
          text: 'select "onboardingRewardedAt" is not null as claimed from user_profile where "userId" = $1',
          values: [world.ids.other],
        },
        {
          text: `select amount, type, note from coin_transaction where "recipientId" = $1 and "entityType" = 'onboarding'`,
          values: [world.ids.other],
        },
        {
          text: `select type, "entityType", "entityId", preview, link from notification
            where "userId" = $1 and preview like '%checklist%'`,
          values: [world.ids.other],
        },
      ],
    },
    {
      endpoint: "GET /api/onboarding/first-week",
      paths: ["/api/onboarding/first-week"],
      before: ready,
      rows: (world) => [
        {
          text: `select "userId", "questId", progress, completed, claimed from user_quest
            where "periodKey" = 'onboarding' and "userId" = any($1) order by 1, 2`,
          values: [Object.values(world.ids)],
        },
      ],
    },
    {
      endpoint: "POST /api/onboarding/first-week",
      paths: ["/api/onboarding/first-week"],
      atOnce: true,
      before: ready,
    },
  ],
};
