import type { Case, Domain, World } from "./cases";

/**
 * Every kind of post there is, by `other` unless said: read by everybody, by some, by nobody, paid, removed, quoted, with
 * a poll. The names are the ids, behind the id of the member of this run.
 */
const id = ({ ids }: World, name: string) => `${ids.member}-${name}`;

const EVERY = [
  "plain",
  "media",
  "followers",
  "private",
  "supporters",
  "circle",
  "paid",
  "bought",
  "warned",
  "deleted",
  "removed",
  "in-open",
  "in-closed",
  "in-off",
  "by-banned",
  "ended",
  "quote-media",
  "quote-warned",
  "quote-deleted",
  "poll-over",
  "poll-timed",
  "poll-counted",
  "poll-quiz",
  "poll-quiz-over",
];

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

    // Reposts by everybody, of what everybody may read and of what they may not. `other` turned those of `member` off.
    for (const [i, [who, name]] of (
      [
        [other, "plain"],
        [admin, "followers"],
        [admin, "circle"],
        [admin, "private"],
        [admin, "supporters"],
        [banned, "media"],
        [other, "in-closed"],
        [admin, "deleted"],
        [other, "quote-media"],
        [other, "paid"],
        [other, "quote-plain"],
      ] as const
    ).entries())
      await db.query(
        `insert into rmheet_repost (id, "rmheetId", "userId", "createdAt") values ($1, $2, $3, now() - $4::interval) on conflict do nothing`,
        [at(`rp${i}`), at(name), who, `${50 + i * 7} minutes`],
      );
    await db.query(
      `insert into repost_mute (id, "userId", "targetId") values ($1, $2, $3) on conflict do nothing`,
      [at("rm"), other, member],
    );
    await db.query(
      `insert into hashtag (id, tag, "postCount", "updatedAt") values ($1, $2, 1, now()) on conflict do nothing`,
      [at("hm"), `mute_${member.toLowerCase()}`],
    );
    await db.query(
      `insert into post_hashtag (id, "hashtagId", "rmheetId", "createdAt") values ($1, $2, $3, now()) on conflict do nothing`,
      [at("hm"), at("hm"), at("plain")],
    );
    await all(
      `insert into feed_signal ("userId", kind, "targetId") values ($1, $2, $3) on conflict do nothing`,
      [
        [admin, "mute_tag", `mute_${member.toLowerCase()}`],
        [admin, "less_author", other],
      ],
    );
    await db.query(
      `insert into blog_post (id, slug, title, date, description, content, tags, "updatedAt") values ($1, $1, 'A "Log"', '2026-02-03', 'Of ours', '', array['a'], now()) on conflict do nothing`,
      [at("log")],
    );
    // It is not to be published yet, so the feed of who wrote it is still Rust's.
    await db.query(
      `insert into scheduled_post (id, "userId", content, "scheduledAt", "updatedAt") values ($1, $2, 'later', now() + interval '1 day', now()) on conflict do nothing`,
      [at("sp"), member],
    );

    // Replies: more than one page, a thread deeper and wider than one answer has, and what was removed or folded away.
    const reply = (
      name: string,
      below: string | null,
      more: Record<string, unknown> = {},
      on = "plain",
    ) => {
      const row = {
        id: at(name),
        rmheetId: at(on),
        userId: other,
        parentId: below && at(below),
        content: `Reply ${name}`,
        createdAt: new Date(Date.now() - 3_000_000 + (order += 1) * 1000),
        updatedAt: new Date(0),
        ...more,
      };
      const names = Object.keys(row);
      return db.query(
        `insert into rmheet_comment (${names.map((n) => `"${n}"`).join()}) values (${names.map((_, i) => `$${i + 1}`).join()}) on conflict do nothing`,
        Object.values(row),
      );
    };
    for (let i = 0; i < 23; i += 1)
      await reply(`c${i}`, null, { likeCount: i, replyCount: 1 });
    await reply("c-gone", null, { deletedAt: new Date(0) });
    await reply("c-removed", null, {
      deletedAt: new Date(0),
      deletedByAdmin: true,
    });
    await reply("c-hidden", null, { hiddenAt: new Date(0), userId: banned });
    for (let i = 0; i < 22; i += 1)
      await reply(`d${i}`, "c22", { userId: [admin, member, other][i % 3]! });
    for (let i = 1; i < 9; i += 1)
      await reply(`e${i}`, i > 1 ? `e${i - 1}` : "d1");
    for (const on of ["media", "private", "paid", "deleted", "in-closed"])
      await reply(`c-on-${on}`, null, {}, on);
    for (const [i, [who, emoji]] of (
      [
        [other, "👍"],
        [admin, "🔥"],
        [member, "🔥"],
      ] as const
    ).entries())
      await db.query(
        `insert into rmheet_comment_reaction (id, "commentId", "userId", emoji) values ($1, $2, $3, $4) on conflict do nothing`,
        [at(`cr${i}`), at("c22"), who, emoji],
      );
    await db.query(
      `insert into rmheet_comment_like (id, "commentId", "userId") values ($1, $2, $3) on conflict do nothing`,
      [at("cl"), at("c22"), member],
    );
    await db.query(
      `insert into rmheet_comment_repost (id, "commentId", "userId") values ($1, $2, $3) on conflict do nothing`,
      [at("cp"), at("d0"), other],
    );
    await db.query(`update rmheet set "pinnedCommentId" = $1 where id = $2`, [
      at("c3"),
      at("plain"),
    ]);
    // Who supports `member`, who sees it on the replies to their post.
    await all(
      `insert into creator_membership (id, "creatorId", "supporterId", "priceCoins", "expiresAt") values ($1, $2, $3, 1, now() + $4::interval) on conflict do nothing`,
      [
        [at("ms1"), member, other, "1 day"],
        [at("ms2"), member, admin, "-1 day"],
      ],
    );
    await all(
      `insert into rmheet_edit (id, "rmheetId", content, "createdAt") values ($1, $2, $3, $4) on conflict do nothing`,
      [
        [at("ed2"), at("media"), "Second", "2026-02-02"],
        [at("ed1"), at("media"), "First", "2026-01-01"],
        [at("ed3"), at("paid"), "Free then", "2026-01-01"],
      ],
    );
    kinds.push(
      await post("long", `${"Zebra ".repeat(20)}"`, {
        imageUrls: ["/a.png"],
        imageAlts: [" ", ` ${"alt ".repeat(60)}`],
      }),
      await post("emoji", `${"z".repeat(79)}👍 cut in half`),
      await post("gif", "", { gifUrl: "https://g.if/x", gifAlt: " moves " }),
      await post("picture", "", { userId: admin, imageUrls: ["/a.png"] }),
      await post("reason", "Zebra", { contentWarning: " why " }),
    );

    // What is equal comes by its id, and these are made in the opposite order of their ids.
    const together = new Date(Date.now() - 5_400_000);
    for (const n of [3, 1, 2]) {
      kinds.push(
        await post(`tie-${n}`, "Quagga beside zebra", {
          userId: admin,
          createdAt: together,
          likeCount: 20 + n,
        }),
      );
      await db.query(
        `insert into hashtag (id, tag, "postCount", "updatedAt") values ($1, $2, 1000000, now()) on conflict do nothing`,
        [at(`tie-${n}`), `tie_${n}_${member.toLowerCase()}`],
      );
      await db.query(
        `insert into community (id, slug, name, "memberCount", "createdById") values ($1, $1, $2, 1000000, $3) on conflict do nothing`,
        [at(`tie-${n}`), `Tie ${4 - n}`, other],
      );
      await db.query(
        `insert into "user" (id, name, email, "followerCount", "updatedAt") values ($1, $2, $1 || '@example.test', 1000000, now()) on conflict do nothing`,
        [at(`tie-${n}`), `Tie ${n}`],
      );
      await db.query(
        `insert into library_document (id, slug, title, description, "pdfKey", official, "createdAt") values ($1, $1, $2, '', $1, true, '2099-01-01') on conflict do nothing`,
        [at(`tie-${n}`), `Tie ${n} ${member}`],
      );
    }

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
      endpoint: "GET /api/rmharks",
      paths: () => {
        const after = (name: string, id: string) =>
          Buffer.from(JSON.stringify({ t: name, i: id })).toString("base64url");
        const later = after(
          new Date(Date.now() - 80 * 60_000).toISOString(),
          "x",
        );
        return [
          "",
          "?limit=50",
          "?feed=following&limit=50",
          "?feed=following&limit=3",
          "?filter=friends",
          "?filter=rmhark&limit=50",
          "?filter=game&limit=5",
          "?filter=app",
          "?filter=blog",
          "?filter=news",
          "?filter=nothing",
          `?limit=50&cursor=${later}`,
          `?limit=4&cursor=${later}`,
          `?feed=following&limit=50&cursor=${later}`,
          "?search=zebra&limit=50",
          "?search=zebra+quoted&limit=50&feed=following",
          '?search="zebra+for"+-friends',
          "?search=+",
          "?search=&cursor=&filter=&limit=0",
        ].map((query) => `/api/rmharks${query}`);
      },
      nodes: () => [
        "/api/rmharks?cursor=2026-01-02&limit=3",
        "/api/rmharks?cursor=eyJ0IjoxfQ&limit=3",
      ],
      fresh: true,
      before: async (world) => {
        const at = (name: string) => id(world, name);
        const { member, other, admin } = world.ids;
        const { db } = world;
        await db.query(
          `update rmheet set audience = 'PUBLIC', "deletedAt" = null, "communityId" = null, "isSensitive" = false, "contentWarning" = null, "imageAlts" = '{}'
           where id = any($1)`,
          [
            [
              "muted-word",
              "poll-open",
              "poll-over",
              "poll-timed",
              "quote-warned",
              "quote-bought",
            ].map(at),
          ],
        );
        await db.query(
          `update rmheet set audience = 'PUBLIC', "imageAlts" = array['one'], "gifAlt" = 'moves' where id = $1`,
          [at("media")],
        );
        await db.query(
          `update user_profile set "hideCountsOnMine" = ("userId" = $1) where "userId" = any($2)`,
          [other, [member, other, admin]],
        );
        await db.query(`delete from post_unlock where "rmheetId" = $1`, [
          at("paid"),
        ]);
        await db.query(
          `insert into follow (id, "followerId", "followingId") values ($1, $2, $3) on conflict do nothing`,
          [at("f1"), member, other],
        );
      },
      meanwhile: async (world) => {
        const at = (name: string) => id(world, name);
        const { member, other, admin } = world.ids;
        const set = (name: string, what: string) =>
          world.db.query(`update rmheet set ${what} where id = $1`, [at(name)]);
        await set("poll-open", `audience = 'PRIVATE'`);
        await set("poll-over", `"deletedAt" = now()`);
        await set("poll-timed", `audience = 'FOLLOWERS'`);
        await set("muted-word", `"communityId" = '${at("open")}'`);
        await set(
          "quote-warned",
          `"isSensitive" = true, "contentWarning" = 'new'`,
        );
        await set("media", `"imageAlts" = array['', 'two'], "gifAlt" = null`);
        await world.db.query(
          `update user_profile set "hideCountsOnMine" = ("userId" <> $1) where "userId" = any($2)`,
          [other, [member, other, admin]],
        );
        await world.db.query(
          `insert into post_unlock (id, "userId", "rmheetId", "pricePaid") values ($1, $2, $3, 5) on conflict do nothing`,
          [at("u2"), member, at("paid")],
        );
        await world.db.query(`delete from follow where id = $1`, [at("f1")]);
      },
    },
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
      endpoint: "GET /api/rmharks/$id",
      paths: (world) =>
        [...EVERY, "none"].map((name) => `/api/rmharks/${id(world, name)}`),
    },
    {
      endpoint: "GET /api/rmharks/$id/comment",
      paths: (world) => {
        const of = (name: string) => `/api/rmharks/${id(world, name)}/comment`;
        const far = (at: string) =>
          `cursor=${Buffer.from(JSON.stringify({ t: at, i: "x" })).toString("base64url")}`;
        return [
          of("plain"),
          `${of("plain")}?${far(new Date(Date.now() - 2_990_000).toISOString())}`,
          `${of("plain")}?parentId=${id(world, "c22")}`,
          `${of("plain")}?parentId=${id(world, "c22")}&${far("2026-01-01T00:00:00.000Z")}`,
          `${of("plain")}?parentId=nothing&cursor=`,
          `${of("media")}?parentId=${id(world, "c22")}`,
          ...[
            "media",
            "private",
            "paid",
            "deleted",
            "in-closed",
            "in-open",
            "by-banned",
            "none",
          ].map(of),
        ];
      },
      nodes: (world) => [
        `/api/rmharks/${id(world, "plain")}/comment?cursor=2026-12-01`,
      ],
    },
    {
      endpoint: "GET /api/rmharks/$id/history",
      paths: (world) =>
        [...EVERY, "none"].map(
          (name) => `/api/rmharks/${id(world, name)}/history`,
        ),
    },
    {
      endpoint: "GET /api/feed/post-head/$id",
      readers: ["nobody", "other"],
      paths: (world) =>
        [...EVERY, "long", "gif", "picture", "reason", "none"].map(
          (name) => `/api/feed/post-head/${id(world, name)}`,
        ),
      nodes: (world) => [`/api/feed/post-head/${id(world, "emoji")}`],
    },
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
          "tie-1",
          "none",
        ].map((name) => `/api/rmharks/${id(world, name)}/similar`),
    } satisfies Case,
  ],
};
