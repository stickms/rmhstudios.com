/**
 * The economy jobs of `rmh-jobs` (web-rs/crates/jobs/src/economy.rs) beside the Node handlers, and each money job run
 * twice at once. How to run it: ./jobs-harness.ts.
 */
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { drawExchange } from "@/lib/gifting/secret-santa";
import { NOTICE_TEMPLATES } from "@/lib/notifications/notice-keys";
import { SHOP_ITEMS } from "@/lib/shop/catalog";
import { NAMES } from "@/server/jobs/rust-names/economy";
import { ago, NOW, jobsDatabase } from "./jobs-harness";

const { url, client, rust, compare } = jobsDatabase("economy");

/** What `rmh-jobs` reads of the Vite build: the shop and the notices, the rest empty. */
const build = join(mkdtempSync(join(tmpdir(), "rmh-jobs-")), "web-rs.json");
writeFileSync(
  build,
  JSON.stringify({
    api: {
      cosmetics: {},
      announcements: { games: [], apps: [] },
      postCard: "",
      tools: [],
      shortcuts: [],
      assistedGames: [],
      storyCard: "",
      articleAds: false,
      businesses: [],
      games: {},
      releases: {},
      mapGames: [],
      mapApps: [],
      officialBuilds: null,
      savedGames: [],
      achievements: [],
      cdn: "",
      faces: {},
      shop: SHOP_ITEMS,
      themes: { official: {}, fallback: null },
      titles: {},
      zones: {},
      diacritics: [],
      notices: NOTICE_TEMPLATES,
    },
  }),
);
const env = { WEB_RS_BUILD: build };

const TABLES = [
  "user",
  "user_profile",
  "coin_transaction",
  "notification",
  "community_goal",
  "community_goal_pledge",
  "scheduled_gift",
  "user_inventory",
  "wishlist_entry",
  "listing",
  "user_birthday",
  "follow",
  "gift_exchange",
  "gift_exchange_member",
  "community",
  "rmheet",
  "community_challenge",
  "community_challenge_entry",
  "community_flair",
  "community_post_flair",
];

const paid = SHOP_ITEMS.filter((item) => item.price > 0 && !item.requiresTier);
const [first, second, third] = paid;

function seed(): string[] {
  const at = (days: number, ms = 0) => `'${ago(days, ms)}'`;
  const users = ["a", "b", "c", "d", "e"];
  const today = { month: NOW.getUTCMonth() + 1, day: NOW.getUTCDate() };
  const year = NOW.getUTCFullYear();
  const goal = (id: string, status: string, days: number) =>
    `insert into community_goal(id,title,unlock,"targetCoins",deadline,status,"createdById") values ('${id}','T','U',100,${at(days)},'${status}','a')`;
  const pledge = (
    goalId: string,
    who: string,
    coins: number,
    refunded = "null",
  ) =>
    `insert into community_goal_pledge("goalId","userId",coins,"refundedAt") values ('${goalId}','${who}',${coins},${refunded})`;
  const gift = (
    id: string,
    to: string | null,
    item: string,
    days: number,
    status = "SCHEDULED",
  ) =>
    `insert into scheduled_gift(id,"senderId","recipientId","itemId",price,"deliverAt",status) values ('${id}','a',${to ? `'${to}'` : "null"},'${item}',7,${at(days)},'${status}')`;
  const wish = (
    id: string,
    who: string,
    item: string,
    target: number | null,
    seen: number | null,
    key: string | null = null,
    kind = "shop_item",
  ) =>
    `insert into wishlist_entry(id,"userId","entityType","entityId","targetPrice","lastSeenPrice","lastAlertKey") values ('${id}','${who}','${kind}','${item}',${target},${seen},${key ? `'${key}'` : "null"})`;
  const member = (
    exchange: string,
    who: string,
    extra = "null",
    tracks = "null",
  ) =>
    `insert into gift_exchange_member(id,"exchangeId","userId","excludeIds",tracks) values ('${exchange}-${who}','${exchange}','${who}',${extra},${tracks})`;
  const exchange = (id: string, kind: string, days: number) =>
    `insert into gift_exchange(id,"organizerId",kind,title,"drawAt","revealAt") values ('${id}','a','${kind}','Swap',${at(days)},${at(-9)})`;
  return [
    ...users.map(
      (id) =>
        `insert into "user"(id,name,handle,"updatedAt") values ('${id}',${id === "b" ? "null" : `'N${id}'`},'h${id}',${at(1)})`,
    ),
    `insert into user_profile(id,"userId",coins,"updatedAt") values ('pb','b',50,${at(1)})`,

    goal("g1", "OPEN", 1),
    goal("g2", "OPEN", -1),
    goal("g3", "REFUNDING", 3),
    goal("g4", "FUNDED", 3),
    pledge("g1", "b", 5),
    pledge("g1", "c", 6),
    pledge("g1", "b", 7),
    pledge("g1", "d", 8, at(2)),
    pledge("g2", "b", 9),
    pledge("g3", "e", 10),
    pledge("g4", "e", 11),

    gift("s1", "b", first!.id, 1),
    gift("s2", "c", second!.id, 1),
    gift("s3", "d", "no-such-item", 1),
    gift("s4", null, first!.id, 1),
    gift("s5", "d", third!.id, -1),
    gift("s6", "d", third!.id, 1, "CANCELLED"),
    `insert into user_inventory(id,"userId","itemId",kind) values ('i1','c','${second!.id}','${second!.kind}')`,

    wish("w1", "b", first!.id, null, first!.price + 5),
    wish("w2", "c", first!.id, first!.price, null),
    wish("w3", "c", second!.id, 999999, 999999),
    wish(
      "w4",
      "d",
      third!.id,
      third!.price,
      third!.price,
      `target:${third!.price}`,
    ),
    wish("w5", "d", "frame-x", 40, 90, null, "market_cosmetic"),
    wish("w6", "e", "frame-none", 40, 90, null, "market_cosmetic"),
    // Every item of the shop, so that today's featured ones are among them.
    ...paid
      .slice(0, 120)
      .map((item, n) => wish(`x${n}`, "e", item.id, null, null)),
    ...[40, 30].map(
      (price) =>
        `insert into listing(id,kind,"sellerId","priceCoins","itemId","inventoryId") values ('l${price}','COSMETIC','a',${price},'frame-x','inv${price}')`,
    ),

    `insert into user_birthday("userId",month,day,"lastNotifiedYear","updatedAt") values ('a',${today.month},${today.day},null,${at(1)}),('b',${today.month},${today.day},${year - 1},${at(1)}),('c',${today.month},${today.day},${year},${at(1)})`,
    ...["b:a", "c:a", "a:b", "d:c"].map((pair) => {
      const [from, to] = pair.split(":");
      return `insert into follow(id,"followerId","followingId") values ('${pair}','${from}','${to}')`;
    }),

    exchange("x1", "GIFT", 1),
    exchange("x2", "GIFT", 1),
    exchange("x3", "MIXTAPE", 1),
    exchange("x4", "GIFT", -1),
    ...users.map((who) => member("x1", who, who === "a" ? "'{b}'" : "null")),
    member("x2", "a"),
    member("x2", "b"),
    ...["a", "b", "c"].map((who) => member("x3", who, "null", `'[{"t":1}]'`)),
    member("x3", "d", "null", "'[]'"),
    member("x4", "a"),

    `insert into community(id,slug,name,"createdById") values ('k','kay','K','a'),('m','em','M','a')`,
    `insert into community_flair(id,"communityId",name) values ('old','m','Challenge winner')`,
    ...["p1", "p2", "p3", "p4"].map(
      (id) =>
        `insert into rmheet(id,"userId",content,"updatedAt") values ('${id}','a','x',${at(1)})`,
    ),
    ...(
      [
        ["h1", "k", 1],
        ["h2", "m", 1],
        ["h3", "k", 1],
        ["h4", "k", -1],
      ] as const
    ).map(
      ([id, where, days]) =>
        `insert into community_challenge(id,"communityId",title,prompt,"submitEndsAt","voteEndsAt","createdById") values ('${id}','${where}','C','P',${at(3)},${at(days)},'a')`,
    ),
    // A tie of votes goes to the earlier entry; an entry nobody voted for wins nothing.
    ...(
      [
        ["e1", "h1", "p1", "b", 3, 1],
        ["e2", "h1", "p2", "c", 3, 2],
        ["e3", "h2", "p3", "d", 1, 1],
        ["e4", "h3", "p4", "e", 0, 1],
      ] as const
    ).map(
      ([id, challenge, post, who, votes, days]) =>
        `insert into community_challenge_entry(id,"challengeId","postId","userId","voteCount","createdAt") values ('${id}','${challenge}','${post}','${who}',${votes},${at(days)})`,
    ),
  ];
}

const { reset } = compare({
  tables: TABLES,
  seed,
  register: async () => [
    (await import("@/lib/economy/jobs.server")).registerEconomyCrons,
    (await import("@/lib/gifting/jobs.server")).registerGiftingCrons,
    (await import("@/lib/communities/jobs.server")).registerCommunityCrons,
  ],
  jobs: NAMES.map((name) => ({ name, env })),
  // Ids each side makes, clocks of its own (Node's defaults are of its frozen clock, the database's of its own), and
  // the draw's random seed with what follows from it.
  clocked: {
    notification: ["id", "createdAt"],
    coin_transaction: ["id", "createdAt"],
    user_profile: ["id", "createdAt", "updatedAt"],
    user_inventory: ["id", "acquiredAt"],
    user_birthday: ["updatedAt"],
    gift_exchange: ["seed", "drawnAt"],
    gift_exchange_member: ["recipientId"],
    community_flair: ["id", "createdAt"],
    community_post_flair: ["flairId", "createdAt"],
  },
});

const rows = async (sql: string) => (await client.query(sql)).rows;

describe.skipIf(!url)("economy jobs in Rust", () => {
  it("draws what the TypeScript draws from the stored seed", async () => {
    await reset();
    await rust(["run", "gifting.exchange-draws", String(NOW.getTime())], env);
    for (const [id, members, exclusions] of [
      [
        "x1",
        ["a", "b", "c", "d", "e"],
        [
          ["a", "b"],
          ["b", "a"],
        ],
      ],
      ["x3", ["a", "b", "c"], []],
    ] as const) {
      const [{ seed: stored }] = await rows(
        `select seed from gift_exchange where id='${id}'`,
      );
      const expected = drawExchange({ members, exclusions, seed: stored });
      expect(expected.ok).toBe(true);
      const got = await rows(
        `select "userId" g, "recipientId" r from gift_exchange_member where "exchangeId"='${id}' and "recipientId" is not null`,
      );
      expect(new Map(got.map((row) => [row.g, row.r]))).toEqual(
        expected.ok && expected.assignments,
      );
    }
  }, 60_000);

  it("never pays or gives twice when run twice at once", async () => {
    for (const name of NAMES) {
      const run = () => rust(["run", name, String(NOW.getTime())], env);
      await reset();
      // One may lose a race and fail (the queue tries it again); the rows are what count.
      await Promise.allSettled([run(), run()]);
      await run();
      const [atOnce] = await snapshotCounts();
      await reset();
      for (let n = 0; n < 3; n++) await run();
      const [inTurn] = await snapshotCounts();
      // A later wishlist run may tell an entry's next reason (price, target, today's shop), as Node's does, so two
      // runs at once need only say no more than runs in turn.
      if (name === "economy.wishlist-alerts") {
        expect(Number(atOnce.notices), name).toBeLessThanOrEqual(
          Number(inTurn.notices),
        );
        atOnce.notices = inTurn.notices;
      }
      expect(atOnce, name).toEqual(inTurn);
    }
  }, 120_000);
});

async function snapshotCounts() {
  return rows(`select
    (select sum(coins)::text from user_profile) coins,
    (select count(*)::text from coin_transaction) moves,
    (select count(*)::text from user_inventory) items,
    (select count(*)::text from notification) notices,
    (select count(*)::text from community_flair) flairs`);
}
