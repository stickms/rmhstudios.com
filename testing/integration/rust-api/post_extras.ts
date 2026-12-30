import type { Domain, World } from "./cases";
import { ago, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-pe-${name}`;

const POSTS = [
  "open",
  "paid",
  "private",
  "followers",
  "blocked",
  "gone",
  "over",
  "closed",
  "bare",
  "nothing",
];
const paths = (tail: string) => (world: World) =>
  POSTS.map((post) => `/api/rmharks/${id(world, post)}/${tail}`);

/** The pictures' descriptions as they were. */
async function restore(world: World) {
  await world.db.query(
    `update rmheet set "imageAlts" = case when id like '%-bare' then '{}'::text[] else array['one', ''] end,
      "gifAlt" = case when "gifUrl" is not null then 'moves' end, "updatedAt" = 'epoch' where id like $1`,
    [`${world.ids.member}-pe-alt-%`],
  );
}

const ALTS = [
  "alt-two",
  "alt-gif",
  "alt-both",
  "alt-required",
  "alt-none",
  "alt-theirs",
  "alt-gone",
  "nothing",
];

export const postExtras: Domain = {
  name: "post_extras",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    const post = (
      name: string,
      userId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId,
      content: `Extra ${name}`,
      createdAt: ago(3, "day"),
      updatedAt: new Date(),
      ...more,
    });
    const hung = [
      post("open", ids.other),
      post("paid", ids.other, { unlockPrice: 5 }),
      post("private", ids.other, { audience: "PRIVATE" }),
      post("followers", ids.other, { audience: "FOLLOWERS" }),
      post("blocked", ids.banned),
      post("gone", ids.other, { deletedAt: new Date(0) }),
      post("over", ids.other, { expiresAt: new Date(0) }),
      post("closed", ids.other, { communityId: `${ids.member}-closed` }),
    ];
    await put(db, "rmheet", [...hung, post("bare", ids.other)]);
    await put(db, "vibe_page", [
      {
        id: at("page"),
        slug: at("page"),
        prompt: "p",
        html: "<p>",
        thumbnailUrl: "/t.png",
        kind: "widget",
        conversationHistory: "[]",
        updatedAt: new Date(),
      },
    ]);
    await put(db, "vibe_page_version", [
      {
        id: at("version"),
        pageId: at("page"),
        prompt: "p",
        title: 'A "vibe"',
        html: "<p>",
        conversationHistory: "[]",
      },
    ]);
    for (const [i, one] of hung.entries()) {
      await put(db, "post_code_embed", [
        { postId: one.id, html: "<b>\u2028</b>", css: "a{}", js: "1" },
      ]);
      await put(db, "post_vibe_embed", [
        { postId: one.id, pageId: at("page"), versionId: at("version") },
      ]);
      await put(db, "exchange_trade_share", [
        {
          id: at(`t${i}`),
          post_id: one.id,
          user_id: one.userId,
          season_id: 3,
          symbol: i % 2 ? "HODL" : "PEAR",
          status: i % 3 ? "closed" : "open",
          qty: i % 2 ? 5 : 12345,
          qty_decimals: i % 2 ? 4 : 0,
          entry_px: 7,
          exit_px: 123456,
          entry_at: "2026-01-02T03:04:05.006Z",
          exit_at: "2026-02-02T00:00:00Z",
          pnl: -5,
          pnl_bp: -250,
          show_amount: i % 2 === 0,
          chart_interval: "1h",
          chart: "[[1,2],[3,4.5]]",
          created_at: "2026-02-03T00:00:00Z",
        },
      ]);
    }
    // Quotes of `open`: more than a page, two at one moment, some that not everybody may read, and quotes of one.
    const moment = ago(1, "day");
    await put(db, "rmheet", [
      ...Array.from({ length: 24 }, (_, i) =>
        post(`q${i}`, i % 2 ? ids.admin : ids.other, {
          originalId: at("open"),
          createdAt: i < 2 ? moment : ago(2 + i, "hour"),
          audience: i === 3 ? "PRIVATE" : i === 4 ? "FOLLOWERS" : "PUBLIC",
          deletedAt: i === 5 ? new Date(0) : null,
        }),
      ),
      post("q-blocked", ids.banned, {
        originalId: at("open"),
        createdAt: ago(30, "minute"),
      }),
      ...Array.from({ length: 5 }, (_, i) =>
        post(`qq${i}`, ids.admin, {
          originalId: at("q0"),
          createdAt: ago(10 + i, "minute"),
        }),
      ),
    ]);
    await put(db, "community", [
      {
        id: at("strict"),
        slug: at("strict").toLowerCase(),
        name: "Strict",
        createdById: ids.other,
        requireImageAlt: true,
      },
    ]);
    const two = ["/a.png", "/b.png"];
    await put(db, "rmheet", [
      post("alt-two", ids.member, { imageUrls: two }),
      post("alt-gif", ids.member, { gifUrl: "https://g.if/x" }),
      post("alt-both", ids.member, {
        imageUrls: two,
        gifUrl: "https://g.if/x",
      }),
      post("alt-required", ids.member, {
        imageUrls: two,
        gifUrl: "https://g.if/x",
        communityId: at("strict"),
      }),
      post("alt-none", ids.member),
      post("alt-theirs", ids.other, { imageUrls: two }),
      post("alt-gone", ids.member, { imageUrls: two, deletedAt: new Date(0) }),
    ]);
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/rmharks/$id/quotes",
      paths: (world) => {
        const cursor = Buffer.from(
          JSON.stringify({
            t: new Date(Date.now() - 6 * 3_600_000).toISOString(),
            i: "x",
          }),
        ).toString("base64url");
        return [
          ...paths("quotes")(world),
          `/api/rmharks/${id(world, "open")}/quotes?cursor=${cursor}`,
          `/api/rmharks/${id(world, "open")}/quotes?cursor=`,
          `/api/rmharks/${id(world, "open")}/quotes?cursor=${"x".repeat(201)}`,
        ];
      },
    },
    { endpoint: "GET /api/rmharks/$id/embed", paths: paths("embed") },
    { endpoint: "GET /api/rmharks/$id/vibe", paths: paths("vibe") },
    { endpoint: "GET /api/rmharks/$id/trade", paths: paths("trade") },
    {
      endpoint: "PUT /api/rmharks/$id/alt-text",
      before: restore,
      paths: (world) =>
        ALTS.map((post) => `/api/rmharks/${id(world, post)}/alt-text`),
      bodies: [
        { alts: ["a", "b"] },
        { alts: [" a\u0000\n\tb ", "  "] },
        { alts: ["", "b"] },
        { alts: ["a"] },
        { alts: ["a", "b", "c", "d", "e"] },
        { alts: ["x".repeat(1001), ""] },
        { gifAlt: " a \n  gif " },
        { gifAlt: null },
        { alts: ["a", "b"], gifAlt: "" },
        { alts: [], gifAlt: "g" },
        { alts: null },
        {},
      ],
      rows: (world) => [
        {
          text: `select id, "imageAlts", "gifAlt", "updatedAt" > 'epoch' as touched from rmheet where id like $1 order by id`,
          values: [`${world.ids.member}-pe-alt-%`],
        },
      ],
    },
  ],
};
