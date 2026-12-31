import { BASE_URL } from "../lib/client";
import type { Domain } from "./cases";
import { ago, put } from "./put";

export const library: Domain = {
  name: "library",
  async seed(world) {
    const { db } = world;
    const { member, other, admin, banned } = world.ids;
    const at = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    const book = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(name),
      slug: at(name),
      title: `Book ${name}`,
      pdfKey: "k",
      uploadedByUserId: other,
      createdAt: ago(9),
      ...more,
    });
    const toc = [
      { title: "One <b>", page: 1, depth: 0 },
      { title: "Two", page: "12" },
      { title: 3, page: null, depth: "1" },
      { title: "", page: 1 },
      { title: "Far", page: "x" },
      { page: 2 },
      "text",
      null,
      { title: ["a", null, 1.5, {}], page: [7], depth: 2.5, more: 1 },
      { title: true, page: true },
    ];
    await put(world, "library_document", [
      book("book", {
        title: "é zebra",
        description: 'About "it"',
        pages: 200,
        coverKey: "c",
        toc: JSON.stringify(toc),
        position: 2,
      }),
      book("plain-book", {
        title: "Zebra",
        pages: 10,
        format: "epub",
        uploadedByUserId: null,
        official: true,
        position: 2,
      }),
      book("hidden-book", { hidden: true }),
      book("odd-book", {
        title: "ezebra",
        format: "other",
        coverKey: "",
        reported: true,
        position: 2,
        toc: '{"a":1}',
      }),
      book("same-1", { title: "Same", createdAt: ago(5) }),
      book("same-2", { title: "Same", createdAt: ago(4) }),
      book("lower", { title: "same" }),
      ...[1, 2, 3, 4, 5, 6].map((n) =>
        book(`shelf-${n}`, { title: `${n * 5} books`, pages: 100 }),
      ),
    ]);
    const mark = (
      docSlug: string,
      minutes: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(`m-${docSlug}-${minutes}`),
      userId: member,
      docSlug: at(docSlug),
      clientId: `${docSlug}-${minutes}`,
      kind: "place",
      page: 50,
      updatedAt: ago(0, minutes),
      ...more,
    });
    await put(world, "library_reader_mark", [
      mark("book", 90),
      mark("plain-book", 91, { location: "e1:2:7/310:455", page: 4 }),
      mark("odd-book", 92, { page: 0 }),
      mark("hidden-book", 93),
      mark("no-book", 94),
      mark("shelf-1", 95, { page: 95 }),
      mark("shelf-2", 96, { page: 94, location: "c4:7" }),
      mark("shelf-3", 97, { page: 500 }),
      mark("shelf-4", 98, { deletedAt: updatedAt }),
      mark("shelf-5", 99, { kind: "bookmark" }),
      mark("shelf-5", 100, { page: 1 }),
      mark("shelf-6", 101, { page: 33 }),
      mark("same-1", 102, { location: "e1:0:0/1:9999" }),
      mark("same-2", 103, { page: 3 }),
      mark("lower", 104, { page: 3 }),
      mark("book", 105, { userId: other, id: at("m-other") }),
    ]);
    const collection = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(name),
      slug: at(name),
      title: `Collection ${name}`,
      ownerUserId: member,
      createdAt: ago(3),
      updatedAt,
      ...more,
    });
    await put(world, "library_collection", [
      collection("mine", { description: "Mine", coverKey: "c", position: 2 }),
      collection("theirs", { ownerUserId: other, position: 1 }),
      collection("official", {
        ownerUserId: null,
        official: true,
        position: 9,
      }),
      collection("hidden", { hidden: true }),
      collection("empty", { createdAt: ago(2), position: 2 }),
    ]);
    await put(
      world,
      "library_collection_item",
      [
        ["mine", "odd-book", 3],
        ["mine", "book", 1],
        ["mine", "hidden-book", 2],
        ["mine", "no-book", 4],
        ["theirs", "book", 0],
        ["official", "plain-book", 0],
      ].map(([to, slug, position]) => ({
        id: at(`i-${to}-${slug}`),
        collectionId: at(`${to}`),
        bookSlug: at(`${slug}`),
        position,
      })),
    );
    await put(world, "album", [
      {
        id: at("album"),
        slug: at("album"),
        title: "Album",
        description: "About it",
        position: 2,
        updatedAt,
      },
      {
        id: at("album-one"),
        slug: at("album-one"),
        title: "One",
        position: 1,
        updatedAt,
      },
      {
        id: at("album-none"),
        slug: at("album-none"),
        title: "None",
        updatedAt,
      },
    ]);
    await put(world, "album_slide", [
      ...["image", "video", "image", "gif"].map((type, n) => ({
        id: at(`slide-${n}`),
        albumId: at("album"),
        type,
        position: 9 - n,
        srcKey: `albums/a/${n}.webp`,
        thumbKey: n === 2 ? `a/${n}.jpg` : `albums/a/${n}.jpg`,
        alt: n === 1 ? "" : `Alt ${n} "x"`,
      })),
      {
        id: at("slide-one"),
        albumId: at("album-one"),
        type: "video",
        srcKey: "albums/x",
        thumbKey: "albums/x.jpg",
      },
    ]);
    await put(world, "playlist", [
      {
        id: at("p1"),
        userId: member,
        name: "Mine",
        itemCount: 3,
        updatedAt: ago(2),
      },
      { id: at("p2"), userId: other, name: "Shared", updatedAt: ago(1) },
      { id: at("p3"), userId: other, name: "Not shared", updatedAt: ago(1) },
      {
        id: at("p4"),
        userId: member,
        name: "Songs",
        kind: "music",
        updatedAt: ago(1),
      },
    ]);
    await put(world, "playlist_collaborator", [
      { id: at("pc"), playlistId: at("p2"), userId: member },
    ]);
    const year = new Date().getUTCFullYear();
    await put(world, "reading_goal", [
      {
        id: at("g1"),
        userId: member,
        year,
        unit: "pages",
        target: 900,
        updatedAt,
      },
      {
        id: at("g2"),
        userId: other,
        year,
        unit: "books",
        target: 5,
        updatedAt,
      },
      {
        id: at("g3"),
        userId: admin,
        year: year - 1,
        unit: "books",
        target: 5,
        updatedAt,
      },
      {
        id: at("g4"),
        userId: banned,
        year,
        unit: "books",
        target: 5,
        updatedAt,
      },
    ]);
    const read = (
      name: string,
      userId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(`e-${name}`),
      userId,
      docSlug: name,
      title: name,
      shelf: "read",
      pages: 120,
      finishedAt: new Date(Date.UTC(year, 0, 1)),
      updatedAt,
      ...more,
    });
    await put(world, "reading_shelf_entry", [
      read("a", member),
      read("b", member, {
        finishedAt: new Date(Date.UTC(year, 11, 31, 23, 59, 59, 999)),
        pages: 30,
      }),
      read("c", member, { finishedAt: new Date(Date.UTC(year + 1, 0, 1)) }),
      read("d", member, { finishedAt: null }),
      read("e", member, { shelf: "reading" }),
      read("f", other),
    ]);
    await put(world, "reading_subscription", [
      { id: at("s1"), userId: member, kind: "blog", createdAt: ago(3) },
      {
        id: at("s2"),
        userId: member,
        kind: "news_story",
        target: world.seeded.story,
        email: true,
        createdAt: ago(2),
      },
      {
        id: at("s3"),
        userId: member,
        kind: "news_story",
        target: "gone",
        inApp: false,
        createdAt: ago(2),
      },
      {
        id: at("s4"),
        userId: member,
        kind: "blog_tag",
        target: world.seeded.story,
        createdAt: ago(1),
      },
      {
        id: at("s5"),
        userId: member,
        kind: "other",
        target: "x",
        createdAt: ago(1),
      },
      { id: at("s6"), userId: other, kind: "news_category", target: "AI" },
      ...Array.from({ length: 102 }, (_, n) => ({
        id: at(`sa${n}`),
        userId: admin,
        kind: n % 50 ? "blog_tag" : "other",
        target: `t${n}`,
        createdAt: ago(1, n >> 1),
      })),
    ]);

    // The games: `member` follows `other` and `admin` (posts.ts). `admin` follows `other` and `banned`.
    await put(world, "follow", [
      { id: at("lf1"), followerId: admin, followingId: banned },
      { id: at("lf2"), followerId: other, followingId: member },
      { id: at("lf3"), followerId: other, followingId: admin },
      { id: at("lf4"), followerId: banned, followingId: member },
    ]);
    await db.query(
      'update "user" set "playtimePrivacy" = $2, "playtimeNoticeDismissedAt" = now() where id = $1',
      [admin, "private"],
    );
    await db.query('update "user" set "playtimePrivacy" = $2 where id = $1', [
      other,
      "followers",
    ]);
    await db.query('update "user" set "playtimePrivacy" = $2 where id = $1', [
      banned,
      "odd",
    ]);
    await db.query(
      'update user_profile set "hideFromLeaderboards" = true where "userId" = $1',
      [admin],
    );
    const now = new Date(Date.now() + 3_600_000);
    await put(
      world,
      "game_playtime",
      [
        [member, "vega", 3],
        [member, "portal", 1],
        [member, "gone", 1],
        [other, "vega", 1],
        [other, "rmhtube", 2],
        [admin, "vega", 1],
      ].map(([userId, gameId, days], n) => ({
        userId,
        gameId,
        totalSeconds: 9,
        // In an hour, so that they play while the test runs.
        lastHeartbeatAt:
          userId === member ? ago(1) : new Date(now.getTime() - n * 60_000),
        lastPlayedAt: ago(Number(days)),
      })),
    );
    const day = (days: number) => ago(days).toISOString().slice(0, 10);
    await put(
      world,
      "game_playtime_day",
      [other, admin, member].flatMap((userId) =>
        ["vega", "portal", "rmhtube", "gone"].flatMap((gameId) =>
          [1, 3, 8].map((days) => ({
            userId,
            gameId,
            day: day(days),
            seconds: 60 * days,
          })),
        ),
      ),
    );
    await put(world, "game_collection_item", [
      ...["Zed", "ángel", "Best", "favorites", "beta"].flatMap((collection) =>
        ["vega", "Portal", "portal"].map((gameId) => ({
          userId: member,
          collection,
          gameId,
        })),
      ),
      { userId: other, collection: "Theirs", gameId: "vega" },
    ]);
    await put(
      world,
      "card_trade",
      [
        ["PENDING", -1],
        ["PENDING", -2],
        ["PENDING", 1],
        ["DECLINED", -1],
      ].map(([status, days], n) => ({
        id: at(`t${n}`),
        fromId: other,
        toId: member,
        status,
        expiresAt: ago(Number(days)),
      })),
    );
    const names = (await import("@/lib/achievements/catalog")).ACHIEVEMENTS.map(
      (one) => one.id,
    );
    for (const by of [other, admin, banned, member])
      await put(world, "user_achievement", [
        ...names.slice(0, 45).map((achievementId, n) => ({
          id: `${by}-u${n}`,
          userId: by,
          achievementId,
          unlockedAt: ago(n >> 3, 5),
          updatedAt,
        })),
        { id: `${by}-u-none`, userId: by, achievementId: names[46], updatedAt },
        {
          id: `${by}-u-gone`,
          userId: by,
          achievementId: "gone",
          unlockedAt: ago(1),
          updatedAt,
        },
        {
          id: `${by}-u-old`,
          userId: by,
          achievementId: names[47],
          unlockedAt: ago(15),
          updatedAt,
        },
      ]);
    for (const by of [other, admin]) {
      await put(world, "game_badge", [
        { userId: by, gameId: "vega", level: 2, craftedAt: ago(2) },
        { userId: by, gameId: "vega", foil: true, level: 1, craftedAt: ago(2) },
        { userId: by, gameId: "gone", level: 1, craftedAt: ago(2) },
      ]);
      await put(world, "game_review", [
        {
          id: `${by}-gr1`,
          userId: by,
          gameId: "vega",
          stars: 4,
          createdAt: ago(1),
          updatedAt,
        },
        {
          id: `${by}-gr2`,
          userId: by,
          gameId: "portal",
          stars: 1,
          createdAt: ago(1),
          moderatedAt: ago(0),
          updatedAt,
        },
      ]);
      await put(world, "game_thread", [
        {
          id: `${by}-gt1`,
          authorId: by,
          gameId: "vega",
          title: 'How "to"?',
          body: "b",
          createdAt: ago(1),
        },
        {
          id: `${by}-gt2`,
          authorId: by,
          gameId: "vega",
          title: "Old",
          body: "b",
          createdAt: ago(20),
        },
      ]);
    }
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/library/front",
      paths: ["/api/library/front"],
      // An admin manages the hidden books too.
      readers: ["nobody", "member", "admin"],
    },
    {
      endpoint: "GET /api/games/library",
      paths: ["/api/games/library"],
      // Friends who are not found in 150 ms are left out, by both. A debug build takes longer than that to open its first
      // connections, so they are open before it is asked.
      before: async () => {
        await Promise.all(
          [1, 2, 3].map(() =>
            fetch(`${BASE_URL}/api/library/front`).then((res) => res.text()),
          ),
        );
      },
    },
    {
      endpoint: "GET /api/reading/subscriptions",
      paths: ["/api/reading/subscriptions"],
    },
  ],
};
