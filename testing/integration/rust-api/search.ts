import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

/** The saved searches that a write adds, changes or drops, put back. */
const savedWrite = {
  fresh: true,
  async before({ db, ids }: World) {
    await db.query(
      `delete from custom_feed where "ownerId" = any($1) and kind = 'search' and name not like 'Search %'`,
      [Object.values(ids)],
    );
    await db.query(
      `insert into custom_feed (id, "ownerId", kind, name, query, "updatedAt") values ($1, $2, 'search', 'Search 1', 'q', now())
       on conflict (id) do update set notify = false`,
      [`${ids.member}-s1`, ids.member],
    );
  },
  rows: ({ ids }: World) => [
    {
      text: `select "ownerId", kind, name, query, types, notify, tags, keywords, "isPublic", visibility::text, pinned,
             "subscriberCount" from custom_feed where "ownerId" = any($1) and kind in ('search', 'feed') order by 1, 2, 3, 4`,
      values: [Object.values(ids)],
    },
  ],
};

export const search: Domain = {
  name: "search",
  async seed({ db, ids }) {
    const feed = (n: number, more: Record<string, unknown> = {}) => ({
      id: `${ids.member}-s${n}`,
      ownerId: ids.member,
      kind: "search",
      name: `Search ${n}`,
      query: `stripes from:@x "${n}"`,
      types: n % 2 ? ["people", "posts"] : [],
      notify: n % 3 === 0,
      createdAt: ago((n >> 1) * 60_000),
      updatedAt: new Date(),
      ...more,
    });
    await put(db, "custom_feed", [
      feed(0, { query: null, types: null }),
      ...Array.from({ length: 27 }, (_, n) => feed(n + 1)),
      feed(90, { kind: "feed", createdAt: ago(0) }),
      feed(91, { ownerId: ids.admin }),
    ]);

    // Names around one word nobody else has: whole, first, inside, mistyped, in a bio, of an account on its way out.
    const word = `q${ids.member
      .toLowerCase()
      .replace(/[^a-z]/g, "")
      .slice(0, 9)}x`;
    // Everybody has another number of followers: two who match alike have no order of their own, with Node either.
    let followers = 400;
    const person = (name: string, more: Record<string, unknown>) => ({
      id: `${ids.member}-p-${name}`,
      followerCount: (followers += 7),
      ...more,
    });
    const sign = String.fromCodePoint(
      0x4e00 +
        ([...ids.member].reduce((sum, c) => sum * 31 + c.charCodeAt(0), 7) %
          20_000),
    );
    // The crowd of a run before this one, which only makes every search slower.
    await db.query(`delete from "user" where id like '%-p-many%'`);
    await people(db, [
      person("whole", { name: word }),
      person("famous", { name: `${word} Smith`, followerCount: 90_000 }),
      person("second", { name: `Zoë ${word}É Ångström`, isVerified: true }),
      person("handle", { name: "Nobody", handle: `${word}_1` }),
      person("user", { username: `the.${word}` }),
      person("typo", {
        name: `Typo ${word.slice(0, 4)}${word[5]}${word[4]}${word.slice(6)}`,
      }),
      person("shown", { name: "Old name" }),
      person("bio", { name: "Quiet" }),
      person("leaving", {
        name: `${word} Leaving`,
        deletionScheduledAt: ago(1, "day"),
      }),
      person("sign", { name: sign }),
      person("percent", { name: `100% ${word}_%` }),
      // So many of one name that the query is a common one.
      ...Array.from({ length: 320 }, (_, n) =>
        person(`many${n}`, { name: `Crowded${word} ${n}`, followerCount: n }),
      ),
    ]);
    const profile = (name: string, more: Record<string, unknown>) => ({
      id: `${ids.member}-p-${name}`,
      userId: `${ids.member}-p-${name}`,
      updatedAt: new Date(),
      ...more,
    });
    await put(db, "user_profile", [
      profile("shown", {
        displayName: `Dr ${word} "New"`,
        customImage: "/n.png",
        hideCountsOnMine: true,
      }),
      profile("bio", { bio: `I once met ${word} in Rome.` }),
    ]);
    await put(db, "user_inventory", [
      {
        id: `${ids.member}-p-i`,
        userId: `${ids.member}-p-whole`,
        itemId: "badge.star",
        kind: "BADGE",
        equipped: true,
      },
    ]);
    return { word, sign };
  },
  cases: [
    { endpoint: "GET /api/search/saved", paths: ["/api/search/saved"] },
    {
      endpoint: "POST /api/search/saved",
      ...savedWrite,
      paths: ["/api/search/saved"],
      bodies: [
        { query: "  new one  " },
        { query: `${"é".repeat(61)}`, types: ["people"], alerts: true },
        { query: "q", types: [] },
        { query: "" },
        { query: "x".repeat(201) },
        { query: "q", types: ["x".repeat(25)] },
        { query: "q", types: Array(13).fill("a") },
        { query: "q", alerts: "yes" },
        {},
        "no",
      ],
    },
    {
      endpoint: "PATCH /api/search/saved/$id",
      ...savedWrite,
      paths: ({ ids }) =>
        ["s1", "s90", "s91", "none"].map(
          (name) => `/api/search/saved/${ids.member}-${name}`,
        ),
      bodies: [{ alerts: true }, { alerts: false }, {}, { alerts: 1 }, "no"],
    },
    {
      endpoint: "DELETE /api/search/saved/$id",
      ...savedWrite,
      paths: ({ ids }) =>
        ["s1", "s90", "s91", "none"].map(
          (name) => `/api/search/saved/${ids.member}-${name}`,
        ),
    },
    {
      endpoint: "GET /api/users/search",
      softLimit: true,
      // It is slow, and leaves out who asks and nobody else.
      readers: ["nobody", "member"],
      paths: ({ ids, seeded }) => {
        const word = seeded.word!;
        const swapped = `${word.slice(0, 4)}${word[5]}${word[4]}${word.slice(6)}`;
        return [
          word,
          `@${word.toUpperCase()}`,
          `%20%23/${word}%20`,
          word.slice(0, 5),
          encodeURIComponent(seeded.sign!),
          word.slice(0, 4),
          `x${word}x`,
          swapped,
          `smith%20${word}`,
          `${word}%20smith`,
          `angstr%C3%B6m%20${word}%C3%A9%20zoe`,
          `dr%20${word}%20new%20one`,
          `100%25%20${word}`,
          `crowded${word}`,
          `crowded${word}%20319`,
          `${word}_1`,
          `the.${word}`,
          `h_${ids.member}`,
          `the%20${word}`,
          "",
          "%20",
          "@",
          "%25",
          "%F0%9F%91%8D",
          "%00",
          `a%00b`,
          `${word}${"%20y".repeat(60)}`,
        ]
          .map((q) => `/api/users/search?q=${q}`)
          .concat("/api/users/search");
      },
    },
  ],
};
