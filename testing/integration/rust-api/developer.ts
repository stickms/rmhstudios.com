/**
 * `/api/v1` behind `withDeveloperApi` (docs/rust-api.md). Every case asks with each of the keys of developer-read.ts,
 * so what the wrapper refuses is compared on every route: what it writes besides (usage, refusals, replays, the limits'
 * counts) is in testing/integration/rust-api-developer.test.ts.
 */
import type { Case, Domain } from "./cases";
import { seedContent } from "./developer-content";
import { achieve, mineCases, seedMine } from "./developer-me";
import { moreCases, seedMore } from "./developer-more";
import { searchCases } from "./developer-search";
import { seedSocial, socialCases } from "./developer-social";
import { seedWrites, writeCases } from "./developer-writes";
import { putHooks, webhookCases } from "./developer-webhooks";
import { forgetSpent, presented, read, seedKeys } from "./developer-read";

const ACHIEVED = [
  "social.first_post",
  "social.posts_10",
  "social.posts_100",
  "game.vega.first_intake",
  "social.followers_500",
  "special.night_owl",
];

export const developer: Domain = {
  name: "developer",
  async seed(world) {
    await seedKeys(world);
    await seedContent(world);
    await seedMine(world);
    await seedSocial(world);
    await seedMore(world);
    await seedWrites(world);
    await putHooks(world);
    await achieve(world, ACHIEVED);
    return {};
  },
  cases: [
    read("/api/v1/games"),
    {
      endpoint: "GET /api/v1/openapi.json",
      paths: ["/api/v1/openapi.json", "/api/v1/openapi.json?x=1"],
    },
    read("/api/v1/me", "/api/v1/me?limit=1"),
    read("/api/v1/me/notifications/unread-count"),
    read(
      "/api/v1/feed",
      "/api/v1/feed?limit=2",
      "/api/v1/feed?limit=0&cursor=",
      "/api/v1/feed?limit=900",
      "/api/v1/feed?cursor=2001-01-01T00:00:00.000Z",
      "/api/v1/feed?cursor=nonsense",
    ),
    read(
      "/api/v1/posts",
      "/api/v1/posts?limit=2",
      "/api/v1/posts?limit=x&cursor=2030-01-01T00:00:00.000Z",
    ),
    read(
      "/api/v1/me/bookmarks",
      "/api/v1/me/bookmarks?limit=2",
      "/api/v1/me/bookmarks?since=2026-01-01T00:00:00Z",
      "/api/v1/me/bookmarks?since=nonsense",
      `/api/v1/me/bookmarks?since=${"x".repeat(41)}`,
    ),
    {
      endpoint: "DELETE /api/v1/posts/$id/bookmark",
      paths: ({ ids }) => [
        `/api/v1/posts/${ids.member}-post4/bookmark`,
        `/api/v1/posts/${ids.member}-none/bookmark`,
      ],
      headers: presented,
      readers: ["nobody", "member"],
      // A test key answers with an id made up for it.
      unstable: ["request_id", "id"],
      // The save is put back, whoever's key took it away.
      before: async ({ db, ids }) => {
        await forgetSpent();
        await db.query(`delete from sync_tombstone where "userId" = any($1)`, [
          [ids.member, ids.other],
        ]);
        await db.query(
          `insert into saved_item (id, "userId", "entityType", "entityId", "createdAt") values ($1, $2, 'rmhark', $3, '2026-01-05T12:00:04') on conflict do nothing`,
          [`${ids.member}-save4`, ids.member, `${ids.member}-post4`],
        );
      },
      rows: ({ ids }) => [
        {
          text: `select "userId", "entityId" from saved_item where "userId" = $1 order by id`,
          values: [ids.member],
        },
        {
          text: `select "userId", kind, "entityId" from sync_tombstone where "userId" = any($1) order by id`,
          values: [[ids.member, ids.other]],
        },
      ],
    },
    read(
      "/api/v1/me/followers",
      "/api/v1/me/followers?limit=1",
      "/api/v1/me/followers?cursor=2026-02-01T00:00:00.000Z_zzz",
      "/api/v1/me/followers?cursor=2026-02-01T00:00:00.000Z",
      "/api/v1/me/followers?cursor=junk",
    ),
    read("/api/v1/me/following", "/api/v1/me/following?limit=1"),
    ...["", "/followers", "/following", "/posts"].map((end): Case => ({
      ...read(`/api/v1/users/$handle${end}`),
      paths: (world) =>
        [
          world.ids.member,
          world.ids.other,
          ...[
            "friend",
            "private",
            "mutuals",
            "blocker",
            "banned",
            "leaving",
          ].map((n) => `${world.ids.member}-${n}`),
        ]
          .map((id) => `/api/v1/users/h_${id.toLowerCase()}${end}`)
          .concat([
            `/api/v1/users/nobody${end}`,
            `/api/v1/users/@h_${world.ids.other.toLowerCase()}${end}?limit=1`,
          ]),
    })),
    read(
      "/api/v1/news",
      "/api/v1/news?limit=1",
      "/api/v1/news?category=rust-dev",
      "/api/v1/news?cursor=2026-01-02T00:00:00.000Z",
    ),
    {
      ...read("/api/v1/news/$slug"),
      paths: [
        "/api/v1/news/rust-dev-one",
        "/api/v1/news/rust-dev-draft",
        "/api/v1/news/none",
      ],
    },
    read(
      "/api/v1/blog",
      "/api/v1/blog?limit=1",
      "/api/v1/blog?cursor=2026-01-02T00:00:00.000Z",
    ),
    {
      ...read("/api/v1/blog/$slug"),
      paths: [
        "/api/v1/blog/rust-dev-one",
        "/api/v1/blog/rust-dev-draft",
        "/api/v1/blog/rust-dev-later",
        "/api/v1/blog/rust-dev-room",
        "/api/v1/blog/none",
      ],
    },
    {
      ...read(
        "/api/v1/builds",
        "/api/v1/builds?limit=1",
        "/api/v1/builds?category=rust-dev",
        "/api/v1/builds?cursor=2026-01-03T00:00:00.000Z",
      ),
      anyOrder: ["tags"],
    },
    {
      ...read("/api/v1/builds/$slug"),
      paths: [
        "/api/v1/builds/rust-dev-paid",
        "/api/v1/builds/rust-dev-free",
        "/api/v1/builds/rust-dev-hidden",
        "/api/v1/builds/none",
      ],
      anyOrder: ["tags"],
    },
    ...mineCases(),
    ...socialCases(),
    ...moreCases(),
    ...writeCases(),
    ...searchCases(),
    ...webhookCases(),
  ],
};
