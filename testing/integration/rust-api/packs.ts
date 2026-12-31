/** Emoji packs, Versecraft's saves and gallery, memories and the day's digest. */
import type { Case, Domain, Ids, World } from "./cases";
import { ago, put } from "./put";

const at = (ids: Ids, name: string) => `${ids.member}-pk-${name}`;
const slug = (ids: Ids, name: string) =>
  at(ids, name).toLowerCase().slice(-40).replace(/_/g, "-");
const PACKS = ["open", "unlisted", "private", "pending", "removed", "mine"];
const LISTINGS = ["a", "b", "c", "gone"];

async function reset({ db, ids }: World) {
  const packs = PACKS.map((name) => at(ids, name));
  const everyone = Object.values(ids);
  await db.query(
    `delete from emoji_pack where "ownerId" = any($1) or slug like 'cafe-cre%' or slug like 'e%' and length(slug) < 6`,
    [everyone],
  );
  for (const [n, name] of PACKS.entries()) {
    const mine = name === "mine";
    await db.query(
      `insert into emoji_pack (id, "ownerId", slug, name, description, visibility, status, "itemCount", "subscriberCount", "createdAt", "updatedAt")
       values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, '2020-01-01')`,
      [
        at(ids, name),
        mine ? ids.member : ids.other,
        slug(ids, name),
        `Pack ${name} zzpk`,
        n % 2 ? 'About "é"' : null,
        ["unlisted", "private"].includes(name) ? name : "public",
        name === "pending"
          ? "PENDING"
          : name === "removed"
            ? "REMOVED"
            : "APPROVED",
        2,
        5,
        new Date(Date.UTC(2026, 0, 1, n)),
      ],
    );
    for (let i = 0; i < 2; i++) {
      await db.query(
        `insert into emoji_pack_item (id, "packId", name, url, alt, position) values ($1, $2, $3, '/u.png', 'alt', $4)`,
        [at(ids, `${name}-${i}`), at(ids, name), `n${i}`, 1 - i],
      );
    }
  }
  for (const [position, name] of ["open", "pending", "private"].entries()) {
    await db.query(
      `insert into emoji_pack_subscription ("packId", "userId", position) values ($1, $2, $3)`,
      [packs[PACKS.indexOf(name)], ids.member, position],
    );
  }
  await db.query(`delete from versecraft_save where "userId" = any($1)`, [
    everyone,
  ]);
  await db.query(`delete from versecraft_progress where "userId" = any($1)`, [
    everyone,
  ]);
  await db.query(
    `insert into versecraft_save (id, "userId", "saveData", "updatedAt") values ($1, $2, '{"b":1,"a":[null,"é"]}', '2020-01-01')`,
    [at(ids, "save"), ids.member],
  );
  await db.query(
    `insert into versecraft_progress (id, "userId", "completedChapters", "totalPlaytime", "updatedAt") values ($1, $2, '["one"]', 9, '2020-01-01')`,
    [at(ids, "progress"), ids.member],
  );
  const listings = LISTINGS.map((name) => at(ids, name));
  await db.query(`delete from versecraft_seed_listing where id = any($1)`, [
    listings,
  ]);
  for (const [n, name] of LISTINGS.entries()) {
    await db.query(
      `insert into versecraft_seed_listing (id, seed, title, "authorId", "ratingSum", "ratingCount", "moderatedAt", "createdAt")
       values ($1, $2, $3, $4, $5, $6, $7, $8)`,
      [
        at(ids, name),
        at(ids, `seed-${name}`),
        `Story ${name}`,
        name === "b" ? ids.member : ids.other,
        [7, 0, 13, 5][n],
        [2, 0, 3, 1][n],
        name === "gone" ? ago(1) : null,
        new Date(Date.UTC(2026, 0, 1, n)),
      ],
    );
  }
  await db.query(
    `insert into versecraft_seed_rating ("listingId", "userId", stars) values ($1, $2, 3)`,
    [at(ids, "a"), ids.member],
  );
  await db.query(`delete from memories_opt_in where "userId" = any($1)`, [
    everyone,
  ]);
  await db.query(`insert into memories_opt_in ("userId") values ($1)`, [
    ids.member,
  ]);
}

const rows: Case["rows"] = ({ ids }) => {
  const everyone = [Object.values(ids)];
  return [
    {
      text: `select "ownerId", slug, name, description, kind, visibility, status, "itemCount", "subscriberCount"
        from emoji_pack where "ownerId" = any($1) order by slug`,
      values: everyone,
    },
    {
      text: `select i.id from emoji_pack_item i join emoji_pack p on p.id = i."packId" where p."ownerId" = any($1) order by 1`,
      values: everyone,
    },
    {
      text: `select "userId", position, p.slug from emoji_pack_subscription s join emoji_pack p on p.id = s."packId"
        where "userId" = any($1) order by 1, 3`,
      values: everyone,
    },
    {
      text: `select "userId", "saveData" from versecraft_save where "userId" = any($1) order by 1`,
      values: everyone,
    },
    {
      text: `select "userId", "completedChapters", "unlockedEndings", "completedRoutes", "totalPoemsWritten", "totalPlaytime"
        from versecraft_progress where "userId" = any($1) order by 1`,
      values: everyone,
    },
    {
      text: `select id, "ratingSum", "ratingCount", forks from versecraft_seed_listing where id = any($1) order by id`,
      values: [LISTINGS.map((name) => at(ids, name))],
    },
    {
      text: `select "listingId", "userId", stars from versecraft_seed_rating where "listingId" = any($1) order by 1, 2`,
      values: [LISTINGS.map((name) => at(ids, name))],
    },
    {
      text: `select "userId" from memories_opt_in where "userId" = any($1) order by 1`,
      values: everyone,
    },
  ];
};

const junk = ["", "nonsense", "null", "[]", {}];
function write(
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
): Case {
  return { endpoint, paths, bodies, rows, before: reset };
}
const packs =
  (tail = "") =>
  ({ ids }: World) =>
    [...PACKS.map((name) => slug(ids, name)), "none"].map(
      (s) => `/api/emoji-packs/${s}${tail}`,
    );
const listing = (ids: Ids, name: string) => ({
  listingId: at(ids, name).slice(0, 40),
});

export const emojiPacks: Domain = {
  name: "packs",
  async seed(world) {
    const { ids } = world;
    await put(
      world,
      "versecraft_world",
      LISTINGS.map((name) => ({
        id: at(ids, `w-${name}`),
        seed: at(ids, `seed-${name}`),
        world: {},
        createdBy: ids.other,
      })),
    );
    await put(world, "daily_digest_snapshot", [
      {
        day: "2099-01-01",
        payload: {
          day: "2099-01-01",
          topPosts: [{ title: 'é "x"', n: 1.5 }],
          news: [],
        },
      },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/emoji-packs",
      before: reset,
      paths: ({ ids }) =>
        [
          "",
          "?q=zzpk",
          "?q=%20PACK%20OPEN%20",
          "?q=about",
          "?q=nothing-here",
          `?cursor=${at(ids, "open")}`,
          `?q=zzpk&cursor=${at(ids, "mine")}`,
          "?cursor=none",
          "?cursor=",
          `?q=${"x".repeat(61)}`,
        ].map((query) => `/api/emoji-packs${query}`),
    },
    { endpoint: "GET /api/emoji-packs/$slug", paths: packs(), before: reset },
    {
      endpoint: "GET /api/emoji-packs/installed",
      paths: ["/api/emoji-packs/installed"],
      before: reset,
    },
    {
      ...write(
        "POST /api/emoji-packs",
        ["/api/emoji-packs"],
        [
          { name: "  Café Créme! " },
          {
            name: "é",
            description: " d ",
            kind: "sticker",
            visibility: "private",
          },
          { name: "" },
          { name: "x".repeat(61) },
          { name: "a", kind: "gif" },
          ...junk,
        ],
      ),
      unstable: ["id"],
    },
    write("DELETE /api/emoji-packs/$slug/items", packs("/items"), ({ ids }) => [
      { itemId: at(ids, "mine-0") },
      { itemId: at(ids, "open-0") },
      { itemId: "" },
      ...junk,
    ]),
    write("POST /api/emoji-packs/$slug/subscribe", packs("/subscribe")),
    write("DELETE /api/emoji-packs/$slug/subscribe", packs("/subscribe")),
    {
      endpoint: "GET /api/versecraft/progress",
      paths: ["/api/versecraft/progress"],
      before: reset,
    },
    {
      endpoint: "GET /api/versecraft/save",
      paths: ["/api/versecraft/save"],
      before: reset,
    },
    {
      ...write(
        "POST /api/versecraft/save",
        ["/api/versecraft/save"],
        [
          { saveData: { scene: 1 } },
          { saveData: [1, 2], progress: {} },
          {
            saveData: {},
            progress: {
              completedChapters: ["x"],
              unlockedEndings: [],
              totalPoemsWritten: 3,
              totalPlaytime: 0,
            },
          },
          { saveData: {}, progress: { totalPlaytime: 1.5 } },
          { saveData: {}, progress: { completedRoutes: [1] } },
          { saveData: {}, progress: null },
          { saveData: "x" },
          { saveData: null },
          { saveData: { big: "x".repeat(500_001) } },
          ...junk,
        ],
      ),
      unstable: ["updatedAt"],
    },
    {
      endpoint: "GET /api/versecraft/seeds",
      paths: ["", "?sort=top", "?sort=new", "?sort=x"].map(
        (query) => `/api/versecraft/seeds${query}`,
      ),
      before: reset,
    },
    write("DELETE /api/versecraft/seeds/$id", ({ ids }) =>
      [...LISTINGS.map((name) => at(ids, name)), "none"].map(
        (id) => `/api/versecraft/seeds/${id}`,
      ),
    ),
    write(
      "POST /api/versecraft/seeds/fork",
      ["/api/versecraft/seeds/fork"],
      ({ ids }) => [
        listing(ids, "a"),
        listing(ids, "gone"),
        { listingId: "none" },
        { listingId: "" },
        ...junk,
      ],
    ),
    write(
      "POST /api/versecraft/seeds/rate",
      ["/api/versecraft/seeds/rate"],
      ({ ids }) => [
        { ...listing(ids, "a"), stars: 5 },
        { ...listing(ids, "b"), stars: 1 },
        { ...listing(ids, "c"), stars: 4 },
        { ...listing(ids, "gone"), stars: 4 },
        { listingId: "none", stars: 4 },
        { ...listing(ids, "a"), stars: 6 },
        { ...listing(ids, "a"), stars: 1.5 },
        ...junk,
      ],
    ),
    write(
      "PUT /api/discovery/memories",
      ["/api/discovery/memories"],
      [{ enabled: true }, { enabled: false }, { enabled: 1 }, ...junk],
    ),
    { endpoint: "GET /api/discovery/today", paths: ["/api/discovery/today"] },
  ],
};
