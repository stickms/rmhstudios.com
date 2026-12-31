/** The glossary, release notes and context notes of the admin desk. A member who is no admin is refused. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-cnt-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 2, n)).toISOString();
const tag = ({ ids }: World) =>
  ids.member
    .slice(-8)
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");

async function terms(world: World) {
  const { db } = world;
  await db.query(`delete from glossary_term where "termKey" like $1`, [
    `%case${tag(world)}%`,
  ]);
  await insert(
    db,
    "glossary_term",
    ["one", "two"].map((name) => ({
      id: id(world, `term-${name}`),
      term: `Case${tag(world)} ${name}`,
      termKey: `case${tag(world)} ${name}`,
      aliases: name === "one" ? ["a1", "a2"] : null,
      definition: "d é",
      linkUrl: name === "one" ? "/wiki" : null,
      createdById: world.ids.admin,
      updatedAt: day(1),
    })),
  );
}

const termRows = (world: World) => [
  {
    text: `select term, "termKey", aliases, definition, "linkUrl", "createdById" from glossary_term
      where "termKey" like $1 order by "termKey"`,
    values: [`%case${tag(world)}%`],
  },
];

async function releases(world: World) {
  const { db } = world;
  await db.query(`delete from release_note where version like 'case-%'`);
  await insert(
    db,
    "release_note",
    (
      [
        ["draft", null, 2],
        ["out", day(3), 3],
      ] as const
    ).map(([name, publishedAt, n]) => ({
      id: id(world, `note-${name}`),
      version: `case-${name}`,
      title: `T ${name}`,
      body: 'b é "q"',
      authorId: world.ids.admin,
      publishedAt,
      createdAt: day(n),
    })),
  );
}

const releaseRows = () => [
  {
    text: `select version, title, body, "authorId", "publishedAt" is null as draft,
      case when "publishedAt" < '2026-12-01' then "publishedAt" end as at
      from release_note where version like 'case-%' order by version, title, body`,
  },
];

const get = (endpoint: string, paths: Case["paths"]): Case => ({
  endpoint,
  paths,
});
const termPaths = (world: World) =>
  ["term-one", "term-two", "nothing"].map(
    (name) => `/api/admin/reading/glossary/${id(world, name)}`,
  );
const notePaths = (world: World) =>
  ["note-draft", "note-out", "nothing"].map(
    (name) => `/api/admin/release-notes/${id(world, name)}`,
  );

const termBodies = (world: World) => [
  {
    term: `  Case${tag(world)}   New `,
    definition: " def é ",
    aliases: [" x1 ", "x1", "y2"],
  },
  { term: `case${tag(world)} ONE`, definition: "d" },
  {
    term: `Case${tag(world)} link`,
    definition: "d",
    linkUrl: " https://example.test/a ",
  },
  { term: `Case${tag(world)} null`, definition: "d", linkUrl: null },
  { term: `Case${tag(world)} bad`, definition: "d", linkUrl: "//evil.test" },
  { term: `Case${tag(world)} bad2`, definition: "d", linkUrl: "http://a.test" },
  { term: `Case${tag(world)} bad3`, definition: "d", linkUrl: "" },
  { term: `Case${tag(world)} a`, definition: "d", aliases: ["x"] },
  {
    term: `Case${tag(world)} a`,
    definition: "d",
    aliases: Array(13).fill("ab"),
  },
  { term: `Case${tag(world)} a`, definition: "d", aliases: null },
  { term: "x", definition: "d" },
  { term: `Case${tag(world)} a`, definition: "x".repeat(601) },
  {},
];

export const adminContent: Domain = {
  name: "admin-content",
  async seed(world) {
    const { db, ids } = world;
    await insert(db, "rmheet", [
      {
        id: id(world, "post"),
        userId: ids.member,
        content: `${"e".repeat(159)}👍 and more`,
        updatedAt: day(1),
      },
    ]);
    await insert(
      db,
      "context_note",
      (
        [
          [false, false],
          [true, false],
          [true, true],
          [false, true],
          [true, false],
        ] as const
      ).map(([visible, hidden], n) => ({
        id: id(world, `ctx${n}`),
        postId: id(world, "post"),
        authorId: n % 2 ? ids.other : ids.admin,
        body: `context ${n}`,
        visible,
        hidden,
        createdAt: day(1 + n),
      })),
    );
    return {};
  },
  cases: [
    get("GET /api/admin/reading/glossary", ["/api/admin/reading/glossary"]),
    {
      endpoint: "POST /api/admin/reading/glossary",
      paths: ["/api/admin/reading/glossary"],
      bodies: termBodies,
      before: terms,
      rows: termRows,
    },
    {
      endpoint: "PATCH /api/admin/reading/glossary/$id",
      paths: termPaths,
      bodies: termBodies,
      before: terms,
      rows: termRows,
    },
    {
      endpoint: "DELETE /api/admin/reading/glossary/$id",
      paths: termPaths,
      before: terms,
      rows: termRows,
    },
    get("GET /api/admin/release-notes", ["/api/admin/release-notes"]),
    {
      endpoint: "POST /api/admin/release-notes",
      paths: ["/api/admin/release-notes"],
      bodies: [
        { version: " case-new ", title: " T é ", body: " b " },
        { version: "case-new", title: "T", body: "b", publish: true },
        { version: "case-new", title: "T", body: "b", publish: false },
        { version: "case-new", title: "T", body: "b", publish: "yes" },
        { version: "case-new", title: "T" },
        { version: `case-${"x".repeat(36)}`, title: "T", body: "b" },
        { version: "case-new", title: "x".repeat(161), body: "b" },
        {},
      ],
      before: releases,
      rows: releaseRows,
    },
    {
      endpoint: "PATCH /api/admin/release-notes/$id",
      paths: notePaths,
      bodies: [
        { title: " Changed " },
        { version: "case-v2", body: "new" },
        { publish: true },
        { publish: false },
        { title: "" },
        { publish: null },
        {},
        [],
      ],
      before: releases,
      rows: releaseRows,
    },
    {
      endpoint: "DELETE /api/admin/release-notes/$id",
      paths: notePaths,
      before: releases,
      rows: releaseRows,
    },
    get("GET /api/admin/context-notes", [
      "/api/admin/context-notes",
      "/api/admin/context-notes?filter=shown",
      "/api/admin/context-notes?filter=pending",
      "/api/admin/context-notes?filter=hidden",
      "/api/admin/context-notes?filter=all",
      "/api/admin/context-notes?filter=",
    ]),
  ],
};
