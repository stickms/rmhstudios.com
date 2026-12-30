import type { Case, Domain, World } from "./cases";

/**
 * Every kind of post there is, by `other` unless said: read by everybody, by some, by nobody, paid, removed, quoted, with
 * a poll. The names are the ids, behind the id of the member of this run.
 */
const id = ({ ids }: World, name: string) => `${ids.member}-${name}`;

export const posts: Domain = {
  name: "posts",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const all = (sql: string, rows: unknown[][]) =>
      Promise.all(rows.map((row) => db.query(sql, row)));
    const at = (name: string) => id(world, name);

    await all(
      `insert into user_profile (id, "userId", "updatedAt") values ($1, $1, now()) on conflict do nothing`,
      [[member], [other], [admin], [banned]],
    );
    await db.query(
      `update user_profile set "displayName" = 'Öther "O"', "customImage" = '/o.png', "hideCountsOnMine" = true where "userId" = $1`,
      [other],
    );
    await db.query(
      `update user_profile set "mutedWords" = array['spoiler', 'gone'], "mutedWordExpiries" = $2 where "userId" = $1`,
      [member, { gone: 5, spoiler: Date.now() + 86_400_000 }],
    );
    // Two things of one kind are worn when a shop error let them be.
    await all(
      `insert into user_inventory (id, "userId", "itemId", kind, equipped) values ($1, $2, $3, $4::text::"ShopItemKind", $5) on conflict do nothing`,
      [
        [at("i1"), other, "color.ocean", "NAME_COLOR", true],
        [at("i2"), other, "badge.star", "BADGE", true],
        [at("i3"), admin, "badge.star", "BADGE", false],
      ],
    );
    await all(
      `insert into follow (id, "followerId", "followingId") values ($1, $2, $3) on conflict do nothing`,
      [
        [at("f1"), member, other],
        [at("f2"), admin, other],
        [at("f3"), member, admin],
      ],
    );
    // `banned` blocked `member`, and `admin` muted `other` until tomorrow and `banned` until yesterday.
    await db.query(
      `insert into user_block (id, "blockerId", "blockedId") values ($1, $2, $3) on conflict do nothing`,
      [at("b1"), banned, member],
    );
    await all(
      `insert into user_mute (id, "muterId", "mutedId", "expiresAt") values ($1, $2, $3, now() + $4::interval) on conflict do nothing`,
      [
        [at("m1"), admin, banned, "1 day"],
        [at("m2"), admin, other, "-1 day"],
      ],
    );
    await db.query(
      `insert into close_friend ("ownerId", "memberId") values ($1, $2) on conflict do nothing`,
      [other, member],
    );
    await all(
      `insert into creator_membership (id, "creatorId", "supporterId", "priceCoins", "expiresAt") values ($1, $2, $3, 1, now() + $4::interval) on conflict do nothing`,
      [
        [at("c1"), other, member, "1 day"],
        [at("c2"), other, admin, "-1 day"],
      ],
    );
    await all(
      `insert into community (id, slug, name, "isPrivate", "createdById", "delistedAt") values ($1, $1, $2, $3, $4, $5) on conflict do nothing`,
      [
        [at("open"), "Open", false, other, null],
        [at("closed"), "Closed", true, other, null],
        [at("off"), "Off the list", false, other, "2026-01-01"],
      ],
    );
    await db.query(
      `insert into community_member (id, "communityId", "userId") values ($1, $2, $3) on conflict do nothing`,
      [at("cm"), at("closed"), member],
    );

    const post = async (
      name: string,
      content: string,
      more: Record<string, unknown> = {},
    ) => {
      const row = {
        id: at(name),
        userId: other,
        content,
        updatedAt: new Date(),
        createdAt: new Date(Date.now() - 3_600_000 - (order += 1) * 60_000),
        likeCount: order % 4,
        viewCount: 7,
        ...more,
      };
      const names = Object.keys(row);
      await db.query(
        `insert into rmheet (${names.map((name) => `"${name}"`).join()}) values (${names.map((name, i) => `$${i + 1}${name === "audience" ? '::"RMHarkAudience"' : ""}`).join()}) on conflict do nothing`,
        Object.values(row),
      );
      return row.id;
    };
    let order = 0;
    const kinds = [
      await post("plain", 'Zebra crossing #rust <b>&"\u2028 👍', {
        userId: member,
        likeCount: 5,
      }),
      await post("media", "Zebra with pictures", {
        imageUrls: ["/a.png", "/b.png"],
        imageAlts: ["one"],
        gifUrl: "https://g.if/x",
        gifAlt: "moves",
        editedAt: new Date(0),
        isTake: true,
        hasNote: true,
        hasEmbed: true,
        hasVibe: true,
        hasTrade: true,
        seriesId: "s",
        expiresAt: new Date("2099-01-01"),
        threadReplyCount: 2,
      }),
      await post("followers", "Zebra for followers", { audience: "FOLLOWERS" }),
      await post("private", "Zebra for me", { audience: "PRIVATE" }),
      await post("supporters", "Zebra for supporters", {
        audience: "SUPPORTERS",
      }),
      await post("circle", "Zebra for friends", { audience: "CIRCLE" }),
      await post("paid", "Zebra that costs", {
        unlockPrice: 5,
        imageUrls: ["/secret.png"],
      }),
      await post("bought", "Zebra that was bought", { unlockPrice: 5 }),
      await post("warned", "Zebra behind a warning", {
        isSensitive: true,
        contentWarning: "stripes",
      }),
      await post("deleted", "Zebra gone", { deletedAt: new Date(0) }),
      await post("removed", "Zebra removed", {
        deletedAt: new Date(0),
        deletedByAdmin: true,
      }),
      await post("in-open", "Zebra in the open", { communityId: at("open") }),
      await post("in-closed", "Zebra among members", {
        communityId: at("closed"),
      }),
      await post("in-off", "Zebra off the list", { communityId: at("off") }),
      await post("by-banned", "Zebra by who blocked", {
        userId: banned,
        likeCount: 9,
      }),
      await post("muted-word", "Zebra SPOILER ahead", { userId: admin }),
      await post("ended", "Zebra that is over", { expiresAt: new Date(0) }),
    ];
    for (const kind of [...kinds])
      kinds.push(
        await post(`quote-${kind.slice(member.length + 1)}`, "Zebra quoted", {
          userId: admin,
          originalId: kind,
        }),
      );
    await db.query(
      `insert into post_unlock (id, "userId", "rmheetId", "pricePaid") values ($1, $2, $3, 5) on conflict do nothing`,
      [at("u"), member, at("bought")],
    );
    for (const [i, [who, name, emoji]] of (
      [
        [member, "plain", "🔥"],
        [other, "plain", "🔥"],
        [admin, "plain", "👍"],
        [member, "media", "🎉"],
      ] as const
    ).entries())
      await db.query(
        `insert into rmheet_reaction (id, "rmheetId", "userId", emoji) values ($1, $2, $3, $4) on conflict do nothing`,
        [at(`r${i}`), at(name), who, emoji],
      );
    await db.query(
      `insert into rmheet_like (id, "rmheetId", "userId") values ($1, $2, $3) on conflict do nothing`,
      [at("l"), at("media"), member],
    );
    await db.query(
      `insert into rmheet_repost (id, "rmheetId", "userId") values ($1, $2, $3) on conflict do nothing`,
      [at("rp"), at("media"), member],
    );
    await db.query(
      `insert into saved_item (id, "userId", "entityType", "entityId") values ($1, $2, 'rmhark', $3) on conflict do nothing`,
      [at("s"), member, at("plain")],
    );

    // A poll of each kind: open, over, that can be extended, ranked and counted, a quiz.
    const result = {
      winnerOptionId: null,
      rounds: [
        { tally: { b: 1, a: 2, 7: 0 }, eliminatedOptionId: "b" },
        { tally: {} },
      ],
      ballots: 3,
      exhausted: 0,
      byElimination: true,
    };
    const polls: Record<string, Record<string, unknown>> = {
      "poll-open": {},
      "poll-over": { closesAt: new Date(0), multiSelect: true },
      "poll-timed": {
        closesAt: new Date("2099-01-01T00:00:00Z"),
        createdAt: new Date("2098-12-04T12:00:00Z"),
        extendedAt: new Date(),
      },
      "poll-ranked": { ranked: true },
      "poll-counted": {
        ranked: true,
        closedAt: new Date(0),
        resultJson: result,
      },
      "poll-quiz": { correctOptionId: "x", explanation: "because" },
      "poll-quiz-over": { correctOptionId: "x", closesAt: new Date(0) },
    };
    for (const [name, more] of Object.entries(polls)) {
      kinds.push(
        await post(name, `Zebra asks ${name}`, {
          userId: name === "poll-quiz" ? member : other,
        }),
      );
      const row = {
        id: at(`${name}-p`),
        rmheetId: at(name),
        question: "Which?",
        ...more,
      } as Record<string, unknown>;
      if (row.correctOptionId)
        row.correctOptionId = at(`${name}-1`).slice(0, 30);
      if (row.resultJson) row.resultJson = JSON.stringify(row.resultJson);
      const names = Object.keys(row);
      await db.query(
        `insert into rmheet_poll (${names.map((n) => `"${n}"`).join()}) values (${names.map((_, i) => `$${i + 1}`).join()}) on conflict do nothing`,
        Object.values(row),
      );
      for (const n of [1, 0, 2]) {
        const option = at(`${name}-${n}`);
        await db.query(
          `insert into rmheet_poll_option (id, "pollId", text, position, "voteCount") values ($1, $2, $3, $4, $5) on conflict do nothing`,
          [option, row.id, `Option ${n}`, n, n * 2],
        );
        if (n < 2 && name !== "poll-open")
          await db.query(
            `insert into rmheet_poll_vote (id, "optionId", "userId", rank) values ($1, $2, $3, $4) on conflict do nothing`,
            [`${option}-v`, option, admin, row.ranked ? 2 - n : null],
          );
      }
    }
    await db.query(
      `insert into hashtag (id, tag, "postCount", "updatedAt") values ($1, $2, 1000000, now()) on conflict do nothing`,
      [at("h"), `zebra_${member.toLowerCase()}`],
    );
    await db.query(
      `insert into post_hashtag (id, "hashtagId", "rmheetId", "createdAt") select $1 || id, $1, id, "createdAt" from rmheet where id = any($2) on conflict do nothing`,
      [at("h"), kinds],
    );
    return { tag: `zebra_${member.toLowerCase()}` };
  },
  cases: [
    {
      endpoint: "GET /api/tags/$tag",
      paths: (world) => {
        const tag = `/api/tags/${world.seeded.tag}`;
        return [
          `${tag}?limit=50`,
          `${tag}?limit=3`,
          `${tag}?limit=3&cursor=${id(world, "warned")}`,
          `${tag}?limit=50&cursor=${id(world, "warned")}`,
          `${tag}?cursor=nothing`,
          `${tag}?limit=0`,
          `${tag}?limit=x&cursor=`,
          `/api/tags/%23${world.seeded.tag!.toUpperCase()}!`,
          "/api/tags/nothing-at-all",
          "/api/tags/%F0%9F%91%8D",
          "/api/tags/%E0%A4%B9%E0%A4%BF%E0%A4%82",
          `/api/tags/${"a".repeat(70)}`,
        ];
      },
    },
    { endpoint: "GET /api/explore", paths: ["/api/explore"] },
    {
      endpoint: "GET /api/rmharks/$id/similar",
      paths: (world) =>
        [
          "plain",
          "media",
          "followers",
          "private",
          "supporters",
          "circle",
          "paid",
          "bought",
          "deleted",
          "in-open",
          "in-closed",
          "by-banned",
          "ended",
          "none",
        ].map((name) => `/api/rmharks/${id(world, name)}/similar`),
    } satisfies Case,
  ],
};
