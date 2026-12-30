import type { Domain } from "./cases";
import { ago, put } from "./put";

export const home: Domain = {
  name: "home",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const at = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    await put(world, "site_era", [
      {
        id: at("b"),
        eraDate: "2026-01-02",
        title: "Two",
        body: "b",
        imageUrl: "/b.png",
      },
      { id: at("a"), eraDate: "2026-01-02", title: "One <b>", body: 'a "\n👍' },
      { id: at("c"), eraDate: "1999-12-31", title: "Old", body: "" },
      { id: at("d"), eraDate: "10000-01-01", title: "Far", body: "" },
    ]);
    // Newer than the one that is announced: not published, a newsroom's, over, not announced, not yet.
    const log = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(name),
      slug: at(name),
      title: `Log ${name} <b>`,
      date: "2026-12-01",
      description: `About ${name}`,
      content: `The text of ${name} 👍`,
      announcement: true,
      announcedAt: ago(0),
      publishedAt: ago(1),
      createdAt: ago(1),
      updatedAt,
      ...more,
    });
    await put(world, "blog_post", [
      log("draft", { status: "draft", date: "9999" }),
      log("newsroom", { newsroomOnly: true, date: "9999" }),
      log("over", { announcementExpiresAt: ago(0.1), announcedAt: ago(0.2) }),
      log("plain-log", { announcement: false, date: "9998" }),
      log("not-yet", { publishedAt: ago(-1), date: "9999" }),
      log("now", {
        image: "/now.png",
        business: "gone-business",
        announcedAt: ago(0.01),
        announcementPostId: at("discussed"),
      }),
      log("before", {
        description: "",
        announcedAt: ago(20),
        business: "rmh-pmc",
      }),
      log("long-ago", { announcedAt: ago(46) }),
    ]);
    await put(world, "blog_announcement_seen", [
      { userId: member, postId: at("now") },
      { userId: other, postId: at("before") },
    ]);
    const notes = [
      [
        "n1",
        0.001,
        "# Better\n\n- one\n * two 👍\n-  three\n• four\n-five",
        ["vega", "no-such", "rmhtube"],
      ],
      ["n2", 0.002, "#  Only words  \nand more", []],
      ["n3", 0.003, " - alone ", ["vega"]],
      ["n4", 0.004, "", ["portal"]],
      ["n5", 0.005, "- five", ["mjify"]],
      ["n6", -1, "- not yet", ["mjify"]],
    ] as const;
    await put(world, "release_note", [
      ...notes.map(([name, days, body, catalogIds]) => ({
        id: at(name),
        version: name,
        title: `Note "${name}"`,
        body,
        publishedAt: ago(days),
        catalogIds,
      })),
      {
        id: at("n7"),
        version: "n7",
        title: "Never",
        body: "- x",
        catalogIds: ["mjify"],
      },
    ]);

    const link = `https://rmhstudios.com/blog/${at("now")}`;
    const post = (
      name: string,
      content: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId: other,
      content,
      updatedAt,
      ...more,
    });
    await put(world, "rmheet", [
      post("discussed", "The old way", { createdAt: ago(60) }),
      post("about-1", `Look: ${link}`),
      post("about-2", `LOOK: ${link.toUpperCase()}. Yes`, {
        createdAt: ago(1),
      }),
      post("about-longer", `Look: ${link}-2`),
      post("about-longer-too", `Look: ${link}_2 ${link}`),
      post("about-old", `Look: ${link}`, { createdAt: ago(2) }),
      post("about-private", `Look: ${link}`, { audience: "PRIVATE" }),
      post("about-followers", `Look: ${link}`, { audience: "FOLLOWERS" }),
      post("about-closed", `Look: ${link}`, { communityId: at("closed") }),
      post("about-deleted", `Look: ${link}`, { deletedAt: updatedAt }),
      post("about-banned", `Look: ${link}`, { userId: banned }),
      post("about-paid", `Look: ${link}`, { unlockPrice: 3 }),
      post("bot-1", "A bot's own words", { userId: admin, createdAt: ago(3) }),
      post("bot-2", "Another bot's", { userId: admin, deletedAt: updatedAt }),
      post("quotes-bot", "As it says", {
        originalId: at("bot-1"),
        createdAt: ago(3),
      }),
      post("quotes-gone", "As it said", { originalId: at("bot-2") }),
      post("bot-other", "About something else", { userId: admin }),
      ...Array.from({ length: 14 }, (_, n) =>
        post(`about-n${n}`, `${n}: ${link}`, { createdAt: ago(0.5, n >> 1) }),
      ),
    ]);
    await put(world, "bot_reaction", [
      {
        botId: admin,
        kind: "announcement",
        refKey: at("now"),
        postId: at("bot-1"),
      },
      {
        botId: other,
        kind: "announcement",
        refKey: at("now"),
        postId: at("bot-2"),
      },
      { botId: member, kind: "announcement", refKey: at("now"), postId: null },
      {
        botId: banned,
        kind: "news",
        refKey: at("now"),
        postId: at("bot-other"),
      },
      {
        botId: banned,
        kind: "announcement",
        refKey: at("before"),
        postId: at("bot-other"),
      },
    ]);
    const likes = 1_000_000 + Math.floor(Date.now() / 1000);
    const build = (name: string, more: Record<string, unknown>) => ({
      id: at(name),
      slug: at(name),
      userId: other,
      title: `Build ${name}`,
      description: "",
      likeCount: likes,
      updatedAt,
      ...more,
    });
    await put(world, "user_build", [
      build("private", { visibility: "PRIVATE", likeCount: likes + 9 }),
      build("curated", { isCurated: true, likeCount: likes + 9 }),
      build("one", { thumbnailUrl: "/one.png", commentCount: 2 }),
      build("two", { userId: member, publishedAt: ago(1) }),
      build("three", { userId: member, publishedAt: ago(2) }),
      build("four", { viewCount: 3 }),
    ]);
    return {};
  },
  cases: [
    { endpoint: "GET /api/museum", paths: ["/api/museum", "/api/museum?x=1"] },
    {
      endpoint: "GET /api/sitewide-announcement",
      paths: ["", "?full=1", "?full=2", "?full=", "?full=2&full=1"].map(
        (query) => `/api/sitewide-announcement${query}`,
      ),
    },
    {
      endpoint: "GET /api/home/updates",
      paths: ["/api/home/updates"],
      readers: ["nobody", "member"],
    },
    {
      endpoint: "GET /api/blog/$slug/related",
      paths: ({ ids }) =>
        ["now", "NOW", "before", "over", "draft", "nothing"].map(
          (name) => `/api/blog/${ids.member}-${name}/related`,
        ),
    },
    { endpoint: "GET /api/explore/map", paths: ["/api/explore/map"] },
  ],
};
