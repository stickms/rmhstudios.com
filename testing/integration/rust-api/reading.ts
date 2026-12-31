import type { Case, Domain, World } from "./cases";
import { ago, put } from "./put";

/** Ids of this file's rows. */
const at = (world: World, name: string) => `rd-${world.ids.member}-${name}`;
const people = (world: World) => Object.values(world.ids);
const year = new Date().getUTCFullYear();

/** Highlights of this file's documents, and the counts of their passages, as they were. */
async function highlights(world: World) {
  const { member, other, admin } = world.ids;
  const doc = at(world, "doc");
  await world.db.query(`delete from reading_highlight where id like 'rd-%'`);
  await world.db.query(
    `delete from reading_passage_stat where "docKey" like 'rd-%'`,
  );
  await world.db.query(
    `delete from sync_tombstone where "userId" = any($1) and "entityId" like 'rd-%'`,
    [people(world)],
  );
  const updatedAt = new Date(Date.UTC(2026, 0, 1));
  const highlight = (
    name: string,
    userId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    userId,
    docKind: "library",
    docKey: doc,
    exact: `A passage ${name}`,
    start: 10,
    end: 20,
    createdAt: new Date(Date.UTC(2026, 0, 2)),
    updatedAt,
    ...more,
  });
  await put(world, "reading_highlight", [
    highlight("mine", member, { note: "A 100% note", unit: "c2" }),
    highlight("mine-public", member, { isPublic: true, unit: "c1" }),
    highlight("mine-news", member, {
      docKind: "news",
      docKey: at(world, "gone"),
      createdAt: new Date(Date.UTC(2026, 0, 3)),
    }),
    highlight("mine-blog", member, {
      docKind: "blog",
      docKey: at(world, "log"),
    }),
    highlight("theirs", other, { isPublic: true, note: "Public <b>" }),
    highlight("theirs-private", other, { note: "Secret" }),
    highlight("admins", admin, { isPublic: true, note: "Muted by member" }),
    ...Array.from({ length: 34 }, (_, n) =>
      highlight(`n${n}`, admin, {
        docKey: at(world, "long"),
        start: n >> 2,
        createdAt: new Date(Date.UTC(2026, 1, 1 + (n >> 2))),
      }),
    ),
  ]);
  await put(world, "reading_passage_stat", [
    ...[
      ["aaaaaaaa", 4],
      ["bbbbbbbb", 3],
      ["cccccccc", 2],
    ].map(([passage, readers], start) => ({
      id: at(world, `s-${passage}`),
      docKind: "library",
      docKey: doc,
      passage,
      sample: `Sample ${passage}`,
      start,
      readers,
      updatedAt,
    })),
  ]);
  await put(
    world,
    "reading_highlight_passage",
    ["mine-public", "theirs"].map((name) => ({
      highlightId: at(world, name),
      statId: at(world, "s-aaaaaaaa"),
      userId: name === "theirs" ? other : member,
    })),
  );
}

const highlightRows = (world: World) => [
  {
    text: `select id, "userId", note, "isPublic" from reading_highlight where id like 'rd-%' and id not like '%-n%' order by id`,
  },
  {
    text: `select "docKey", unit, passage, sample, start, readers from reading_passage_stat
      where "docKey" like 'rd-%' order by 1, 2, 3`,
  },
  {
    text: `select l."highlightId", s.passage, l."userId" from reading_highlight_passage l
      join reading_passage_stat s on s.id = l."statId" where s."docKey" like 'rd-%' order by 1, 2`,
  },
  {
    text: `select "userId", kind, "entityId" from sync_tombstone where "userId" = any($1) and "entityId" like 'rd-%' order by 1, 3`,
    values: [people(world)],
  },
];

const oneHighlight = (world: World) =>
  ["mine", "mine-public", "theirs", "theirs-private", "none"].map(
    (name) => `/api/reading/highlights/${at(world, name)}`,
  );

const searches = [
  "",
  "?sort=oldest",
  "?sort=document",
  "?sort=newest&kind=library",
  "?q=100%25",
  "?q=%20PASSAGE%20",
  "?q=_",
  "?q=a%5C",
  "?q=",
  "?hasNote=true&visibility=private",
  "?visibility=public",
  "?hasNote=false",
  "?kind=other",
  `?q=${"x".repeat(201)}`,
  `?cursor=${"x".repeat(65)}`,
  "?cursor=none",
  "?cursor=",
].map((query) => `/api/reading/highlights/search${query}`);

/** Settings, goals, shelves and subscriptions of the four, as they were. */
async function settings(world: World) {
  const { member, other, admin } = world.ids;
  const ids = people(world);
  for (const table of [
    "reading_prefs",
    "reading_goal",
    "reading_shelf_entry",
    "reading_subscription",
    "reading_time_day",
  ])
    await world.db.query(`delete from ${table} where "userId" = any($1)`, [
      ids,
    ]);
  await world.db.query(
    `delete from sync_tombstone where "userId" = any($1) and kind = 'shelf_entry'`,
    [ids],
  );
  const updatedAt = new Date(Date.UTC(2026, 0, 1));
  await put(world, "reading_prefs", [
    {
      userId: member,
      wantPublic: true,
      trackTime: true,
      weeklyMinutesTarget: 60,
    },
  ]);
  await put(world, "reading_goal", [
    {
      id: at(world, "g"),
      userId: member,
      year,
      unit: "pages",
      target: 500,
      updatedAt,
    },
  ]);
  await put(
    world,
    "reading_shelf_entry",
    [
      ["a", member, "read", new Date(Date.UTC(year, 0, 2))],
      ["b", member, "want", null],
      ["c", other, "reading", null],
    ].map(([slug, userId, shelf, finishedAt], n) => ({
      id: at(world, `e-${slug}`),
      userId,
      docSlug: slug,
      title: `Title ${slug}`,
      shelf,
      pages: 40 + n,
      finishedAt,
      createdAt: updatedAt,
      updatedAt,
    })),
  );
  await put(world, "reading_subscription", [
    {
      id: at(world, "sub"),
      userId: member,
      kind: "blog",
      createdAt: updatedAt,
    },
    {
      id: at(world, "sub-story"),
      userId: member,
      kind: "news_story",
      target: at(world, "story").toLowerCase(),
      createdAt: updatedAt,
    },
    {
      id: at(world, "sub-odd"),
      userId: member,
      kind: "odd",
      createdAt: updatedAt,
    },
    ...Array.from({ length: 100 }, (_, n) => ({
      id: at(world, `full${n}`),
      userId: admin,
      kind: "blog_tag",
      target: `t${n}`,
      createdAt: updatedAt,
    })),
  ]);
  await put(world, "reading_time_day", [
    {
      userId: member,
      day: "2026-01-01",
      docKind: "library",
      docKey: at(world, "doc"),
      seconds: 90,
      updatedAt,
    },
    {
      userId: member,
      day: "2026-01-02",
      docKind: "library",
      docKey: at(world, "doc"),
      seconds: 10,
      updatedAt,
    },
  ]);
}

const settingRows = (world: World) =>
  [
    `select "userId", "wantPublic", "readingPublic", "readPublic", "trackTime", "weeklyMinutesTarget"
      from reading_prefs where "userId" = any($1) order by 1`,
    `select "userId", year, unit::text, target from reading_goal where "userId" = any($1) order by 1, 2`,
    `select "userId", "docSlug", shelf::text from reading_shelf_entry where "userId" = any($1) order by 1, 2`,
    `select "userId", kind, target, "inApp", email from reading_subscription where "userId" = any($1) order by 1, 2, 3`,
    `select "userId", day, seconds from reading_time_day where "userId" = any($1) order by 1, 2`,
    `select "userId", kind, "entityId" from sync_tombstone where "userId" = any($1) and kind = 'shelf_entry' order by 1, 3`,
  ].map((text) => ({ text, values: [people(world)] }));

const writes = (
  endpoint: string,
  more: Pick<Case, "paths" | "bodies">,
): Case => ({ endpoint, before: settings, rows: settingRows, ...more });

const goalPaths = [
  "",
  `?year=${year}`,
  "?year=2000",
  "?year=1999",
  "?year=x",
].map((query) => `/api/reading/goal${query}`);

export const reading: Domain = {
  name: "reading",
  async seed(world) {
    const { member, admin } = world.ids;
    const updatedAt = new Date();
    await put(world, "library_document", [
      {
        id: at(world, "doc"),
        slug: at(world, "doc"),
        title: "Rd book",
        pdfKey: "k",
        hidden: true,
      },
    ]);
    await put(world, "news_story", [
      {
        id: at(world, "story"),
        slug: at(world, "story").toLowerCase(),
        title: "A story",
        createdAt: ago(1),
        updatedAt,
      },
    ]);
    await put(world, "glossary_term", [
      {
        id: at(world, "term"),
        term: "Zenith",
        termKey: at(world, "zenith"),
        definition: "The top",
        updatedAt,
      },
      {
        id: at(world, "term2"),
        term: "apex",
        termKey: at(world, "apex"),
        aliases: ["Peak", "é"],
        definition: "Also",
        linkUrl: "/x",
        updatedAt,
      },
    ]);
    await put(world, "user_mute", [
      { id: at(world, "mute"), muterId: member, mutedId: admin },
    ]);
    await highlights(world);
    await settings(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/reading/doc",
      paths: (world) => [
        `/api/reading/doc?kind=library&key=${at(world, "doc")}`,
        `/api/reading/doc?kind=blog&key=${at(world, "log")}`,
        "/api/reading/doc?kind=news&key=none",
        "/api/reading/doc?kind=other&key=a",
        "/api/reading/doc?kind=blog",
        `/api/reading/doc?kind=blog&key=${"x".repeat(201)}`,
      ],
    },
    {
      endpoint: "GET /api/reading/highlights",
      paths: (world) =>
        ["", "?cursor=", "?cursor=none", `?cursor=${"x".repeat(65)}`]
          .concat(
            ["mine", "theirs", "n0", "n30", "n33"].map(
              (name) => `?cursor=${at(world, name)}`,
            ),
          )
          .map((query) => `/api/reading/highlights${query}`),
    },
    {
      endpoint: "GET /api/reading/highlights/search",
      paths: (world) =>
        searches.concat(
          ["newest", "oldest", "document"].flatMap((sort) =>
            ["mine", "n3", "n30", "theirs"].map(
              (name) =>
                `/api/reading/highlights/search?sort=${sort}&cursor=${at(world, name)}`,
            ),
          ),
        ),
    },
    {
      endpoint: "PATCH /api/reading/highlights/$id",
      before: highlights,
      rows: highlightRows,
      paths: oneHighlight,
      bodies: [
        { note: "  Changed  " },
        { note: "   " },
        { note: null },
        {
          isPublic: true,
          passages: [
            { passage: "aaaaaaaa", sample: "New sample", start: 3 },
            { passage: "0123456789ab", sample: "Another", start: 4 },
          ],
        },
        { isPublic: true },
        { isPublic: false },
        {
          isPublic: true,
          passages: [{ passage: "XYZ", sample: "s", start: 1 }],
        },
        { passages: [] },
        { isPublic: "true" },
        { note: "x".repeat(2001) },
        {},
      ],
    },
    {
      endpoint: "DELETE /api/reading/highlights/$id",
      before: highlights,
      rows: highlightRows,
      paths: oneHighlight,
    },
    { endpoint: "GET /api/reading/shelves", paths: ["/api/reading/shelves"] },
    writes("DELETE /api/reading/shelves", {
      paths: ["?slug=a", "?slug=c", "?slug=none", "?slug=", ""].map(
        (query) => `/api/reading/shelves${query}`,
      ),
    }),
    writes("PUT /api/reading/shelves/prefs", {
      paths: ["/api/reading/shelves/prefs"],
      bodies: [
        { wantPublic: false },
        { readingPublic: true, readPublic: true },
        { wantPublic: 1 },
        { other: true },
        {},
      ],
    }),
    { endpoint: "GET /api/reading/goal", paths: goalPaths },
    writes("PUT /api/reading/goal", {
      paths: ["/api/reading/goal"],
      bodies: [
        { year, unit: "books", target: 12 },
        { year: 2001, unit: "pages", target: 1 },
        { year, unit: "minutes", target: 1 },
        { year, unit: "books", target: 0 },
        { year: "2026", unit: "books", target: 1 },
        {},
      ],
    }),
    writes("DELETE /api/reading/goal", { paths: goalPaths }),
    writes("DELETE /api/reading/time", { paths: ["/api/reading/time"] }),
    {
      endpoint: "GET /api/reading/time/prefs",
      paths: (world) =>
        [
          "",
          `?kind=library&key=${at(world, "doc")}`,
          "?kind=library",
          "?kind=blog&key=none",
          "?kind=x&key=a",
          "?key=",
        ].map((query) => `/api/reading/time/prefs${query}`),
    },
    writes("PUT /api/reading/time/prefs", {
      paths: ["/api/reading/time/prefs"],
      bodies: [
        { trackTime: false },
        { weeklyMinutesTarget: null },
        { trackTime: true, weeklyMinutesTarget: 2000 },
        { weeklyMinutesTarget: 9 },
        { trackTime: null },
        {},
      ],
    }),
    writes("POST /api/reading/subscriptions", {
      paths: ["/api/reading/subscriptions"],
      bodies: (world) => [
        { kind: "blog" },
        { kind: "blog", target: "x" },
        { kind: "news_category", target: " AI " },
        { kind: "news_category", target: "ai" },
        { kind: "news_story", target: at(world, "story").toLowerCase() },
        { kind: "news_story", target: "none" },
        { kind: "news_story", target: "-Bad" },
        { kind: "blog_tag", target: "no-such-tag" },
        { kind: "blog_tag" },
        { kind: "blog_tag", target: "x".repeat(81) },
        { kind: "odd" },
        {},
      ],
    }),
    writes("PATCH /api/reading/subscriptions/$id", {
      paths: (world) =>
        ["sub", "sub-story", "sub-odd", "none"].map(
          (name) => `/api/reading/subscriptions/${at(world, name)}`,
        ),
      bodies: [
        { inApp: false },
        { email: true, inApp: true },
        { email: 1 },
        {},
      ],
    }),
    writes("DELETE /api/reading/subscriptions/$id", {
      paths: (world) =>
        ["sub", "none"].map(
          (name) => `/api/reading/subscriptions/${at(world, name)}`,
        ),
    }),
  ],
};
