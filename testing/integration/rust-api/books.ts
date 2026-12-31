import type { Case, Domain, World } from "./cases";
import { ago, put } from "./put";

/** One moment for every reset: the same rows for both servers. */
const NOW = Date.now();
const past = (days: number) => new Date(NOW - days * 86_400_000);

/** Ids of this file's rows. */
const at = (world: World, name: string) => `bk-${world.ids.member}-${name}`;
const people = (world: World) => Object.values(world.ids);
const cid = (world: World, name: string) =>
  `bk-${world.ids.member.replace(/[^A-Za-z0-9]/g, "")}-${name}`;
/** A mark's own id: 21 to 40 characters. */
const mid = (n: number) => `bk-mark-0000000000000000-${n}`;

/** The marks of everybody in this file's books, as they were. */
async function marks(world: World) {
  const { member, other } = world.ids;
  await world.db.query(
    `delete from library_reader_mark where "docSlug" like 'bk-%'`,
  );
  const mark = (
    userId: string,
    n: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, `m-${userId}-${n}`),
    userId,
    docSlug: at(world, "book"),
    clientId: mid(n),
    kind: "bookmark",
    page: 5,
    createdAt: new Date(Date.UTC(2026, 0, 1, 0, 0, n)),
    updatedAt: new Date(Date.UTC(2026, 0, 2)),
    ...more,
  });
  await put(world, "library_reader_mark", [
    mark(member, 1, { location: "e1:1:2/3:400", label: "Here" }),
    mark(member, 2, { kind: "note", page: 2, label: "#fff", body: 'A "note"' }),
    mark(member, 3, { page: 2 }),
    mark(member, 4, { deletedAt: past(1), updatedAt: past(1) }),
    mark(member, 5, { deletedAt: past(40), updatedAt: past(40) }),
    mark(member, 6, {
      docSlug: at(world, "other-book"),
      deletedAt: past(40),
      updatedAt: past(40),
    }),
    mark(member, 7, {
      clientId: "place",
      kind: "place",
      page: 9,
      location: "e1:0:0/1:90",
    }),
    mark(other, 1, { kind: "note", body: "theirs" }),
  ]);
}

const markRows = (world: World) => [
  {
    text: `select "userId", "docSlug", "clientId", kind, page, location, label, body, "deletedAt", "createdAt", "updatedAt"
      from library_reader_mark where "userId" = any($1) and "docSlug" like 'bk-%' order by 1, 2, 3`,
    values: [people(world)],
  },
];

const sent = (n: number, more: Record<string, unknown> = {}) => ({
  id: mid(n),
  kind: "bookmark",
  page: 5,
  location: null,
  label: "New",
  body: null,
  createdAt: Date.UTC(2026, 0, 1),
  updatedAt: Date.UTC(2026, 0, 3),
  deletedAt: null,
  ...more,
});

async function collections(world: World) {
  const { member, other } = world.ids;
  // And what a request has made: its id is the server's.
  await world.db.query(
    `delete from library_collection where id like 'bk-%'
      or ("ownerUserId" = any($1) and id ~ '^c[0-9a-z]{24}$')`,
    [people(world)],
  );
  await world.db.query(
    `delete from admin_audit_log where "targetType" = 'LibraryCollection' and "adminId" = any($1)`,
    [people(world)],
  );
  const updatedAt = new Date(Date.UTC(2026, 0, 1));
  await put(world, "library_collection", [
    {
      id: cid(world, "mine"),
      slug: cid(world, "mine"),
      title: "Bk mine",
      description: "Mine",
      ownerUserId: member,
      createdAt: past(2),
      position: 3,
      updatedAt,
    },
    {
      id: cid(world, "theirs"),
      slug: cid(world, "theirs"),
      title: "Bk theirs",
      ownerUserId: other,
      createdAt: past(2),
      position: 4,
      updatedAt,
    },
    // Takes the slug that a new one of this name would have.
    {
      id: cid(world, "slug"),
      slug: "new-shelf",
      title: "Bk slug",
      createdAt: past(2),
      updatedAt,
    },
  ]);
  await put(
    world,
    "library_collection_item",
    ["book", "other-book", "hidden"].map((slug, position) => ({
      id: cid(world, `i-${slug}`),
      collectionId: cid(world, "mine"),
      bookSlug: at(world, slug),
      position,
    })),
  );
}

const collectionRows = (world: World) => [
  {
    text: `select slug, title, description, "ownerUserId", official, position from library_collection
      where "ownerUserId" = any($1) or id like 'bk-%' order by slug`,
    values: [people(world)],
  },
  {
    text: `select "collectionId", "bookSlug", position from library_collection_item
      where "collectionId" like 'bk-%' order by 1, 2`,
  },
];

const oneCollection = (world: World) =>
  ["mine", "theirs", "none", "a.b", "a%20b"].map(
    (name) =>
      `/api/library/collection/${name.includes(".") || name.includes("%") ? name : cid(world, name)}`,
  );

/** What an admin does is written down, by Node behind its answer and without waiting for it. */
const audited = (
  endpoint: string,
  more: Pick<Case, "paths" | "bodies">,
): Case => ({
  endpoint,
  readers: ["admin"],
  before: async (world) => {
    await new Promise((done) => setTimeout(done, 250));
    await collections(world);
  },
  rows: (world) => [
    { text: "select * from bk_audit($1)", values: [people(world)] },
  ],
  ...more,
});

const mine = (world: World) => [
  `/api/library/collection/${cid(world, "theirs")}`,
];
const mineItems = (world: World) => [
  `/api/library/collection/${cid(world, "theirs")}/items`,
];

const writes = (
  endpoint: string,
  more: Pick<Case, "paths" | "bodies">,
): Case => ({
  endpoint,
  before: collections,
  rows: collectionRows,
  ...more,
});

export const books: Domain = {
  name: "books",
  async seed(world) {
    await world.db.query(
      `delete from library_collection where slug ~ '^(new-shelf-|new-und|new-both|new-audited|42)'`,
    );
    await world.db.query(`create or replace function bk_audit(ids text[])
      returns table ("adminId" text, action varchar, "targetType" varchar, detail varchar) language plpgsql as $$
      begin
        perform pg_sleep(0.25);
        return query select a."adminId", a.action, a."targetType", a.detail from admin_audit_log a
          where a."targetType" = 'LibraryCollection' and a."adminId" = any(ids) order by a.action, a.detail;
      end $$`);
    const { member, other } = world.ids;
    const book = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(world, name),
      slug: at(world, name),
      title: `Bk ${name}`,
      pages: 100,
      pdfKey: "k",
      uploadedByUserId: member,
      createdAt: ago(8),
      ...more,
    });
    await put(world, "library_document", [
      book("book", { coverKey: "c" }),
      book("other-book", { uploadedByUserId: other, createdAt: ago(7) }),
      book("hidden", { hidden: true, coverKey: "" }),
      book("to-report", { uploadedByUserId: null }),
    ]);
    await marks(world);
    await collections(world);
    await put(world, "library_quota_request", [
      {
        id: at(world, "q"),
        userId: other,
        requestedTotal: 30,
        reason: "more",
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/library/$slug/marks",
      paths: (world) =>
        ["book", "other-book", "hidden", "none"]
          .map((slug) => `/api/library/${at(world, slug)}/marks`)
          .concat(`/api/library/${"x".repeat(201)}/marks`),
    },
    {
      endpoint: "PUT /api/library/$slug/marks",
      before: marks,
      rows: markRows,
      paths: (world) =>
        ["book", "hidden", "none"].map(
          (slug) => `/api/library/${at(world, slug)}/marks`,
        ),
      bodies: [
        {},
        {
          marks: [
            sent(1, { updatedAt: Date.UTC(2026, 0, 1) }),
            sent(2, { kind: "note", body: "newer", page: 3 }),
            sent(3, { kind: "note", body: "a bookmark stays one" }),
            sent(4, { updatedAt: Date.UTC(2027, 0, 1) - 31_000_000_000 }),
            sent(8),
            sent(9, { deletedAt: 1, label: "gone" }),
          ],
          place: { page: 12, location: null, updatedAt: Date.UTC(2026, 0, 5) },
        },
        // The same moment: the tombstone wins, then the larger content.
        {
          marks: [
            sent(1, {
              updatedAt: Date.UTC(2026, 0, 2),
              deletedAt: Date.UTC(2026, 0, 2),
            }),
            sent(3, { updatedAt: Date.UTC(2026, 0, 2), page: 2, label: "z" }),
          ],
          place: { page: 1, location: "x", updatedAt: 0 },
        },
        // Without a location, on the same page and on another.
        {
          marks: [
            { ...sent(1), location: undefined },
            { ...sent(3), location: undefined, page: 8 },
            { ...sent(10), location: undefined },
          ],
        },
        { marks: [sent(8, { label: "first" }), sent(8, { label: "second" })] },
        { marks: [sent(8, { body: "no" })] },
        { marks: [sent(8, { id: "short" })] },
        { marks: [sent(8, { label: undefined })] },
        { marks: Array.from({ length: 51 }, (_, n) => sent(100 + n)) },
        { marks: null },
        { place: { page: 0, location: null, updatedAt: 1 } },
        [],
        "not json",
      ],
    },
    {
      endpoint: "DELETE /api/library/$slug/marks",
      before: marks,
      rows: markRows,
      paths: (world) =>
        ["book", "hidden", "none"].map(
          (slug) => `/api/library/${at(world, slug)}/marks`,
        ),
    },
    { endpoint: "GET /api/library/continue", paths: ["/api/library/continue"] },
    {
      endpoint: "POST /api/library/$slug",
      before: async (world) => {
        await world.db.query(
          "update library_document set reported = false where id = $1",
          [at(world, "to-report")],
        );
      },
      rows: (world) => [
        {
          text: "select slug, reported from library_document where id like $1 order by slug",
          values: [`bk-${world.ids.member}-%`],
        },
      ],
      paths: (world) =>
        ["to-report", "none"].map((slug) => `/api/library/${at(world, slug)}`),
    },
    { endpoint: "GET /api/library/quota", paths: ["/api/library/quota"] },
    {
      endpoint: "POST /api/library/quota",
      before: async (world) => {
        await world.db.query(
          `delete from library_quota_request where "userId" = any($1) and id <> $2`,
          [people(world), at(world, "q")],
        );
      },
      rows: (world) => [
        {
          text: `select "userId", "requestedTotal", reason, status from library_quota_request
            where "userId" = any($1) order by 1, 2`,
          values: [people(world)],
        },
      ],
      paths: ["/api/library/quota"],
      bodies: [
        { requestedTotal: 40, reason: "é".repeat(999) + "👍" },
        { requestedTotal: "25.9" },
        { requestedTotal: [30], reason: 5 },
        { requestedTotal: 0 },
        { requestedTotal: null },
        { requestedTotal: 100_001 },
        {},
        "",
        "not json",
        [],
        null,
      ],
    },
    {
      endpoint: "GET /api/library/collections",
      paths: ["/api/library/collections"],
    },
    writes("POST /api/library/collections", {
      paths: ["/api/library/collections"],
      bodies: [
        { title: "  New shelf  ", description: " About " },
        { title: "New Ünd <b> 3!" },
        { title: 42, description: 7 },
        { title: "" },
        { title: "x".repeat(121) },
        { title: "New y", description: "d".repeat(501) },
        {},
        "not json",
        "null",
      ],
    }),
    writes("PATCH /api/library/collection/$id", {
      paths: oneCollection,
      bodies: [
        { title: " New name " },
        { description: " New about " },
        { title: "New both", description: "" },
        { title: "" },
        { title: "New z", description: "d".repeat(501) },
        { description: "d".repeat(501) },
        { title: 5 },
        {},
        "null",
      ],
    }),
    writes("DELETE /api/library/collection/$id", { paths: oneCollection }),
    writes("POST /api/library/collection/$id/items", {
      paths: (world) =>
        ["mine", "theirs", "none"].map(
          (name) => `/api/library/collection/${cid(world, name)}/items`,
        ),
      bodies: (world) => [
        { bookSlug: at(world, "to-report") },
        { bookSlug: at(world, "book") },
        { bookSlug: at(world, "other-book") },
        { bookSlug: "none" },
        { bookSlug: 5 },
        {},
        "null",
      ],
    }),
    writes("DELETE /api/library/collection/$id/items", {
      paths: (world) =>
        ["mine", "theirs"].map(
          (name) => `/api/library/collection/${cid(world, name)}/items`,
        ),
      bodies: (world) => [
        { bookSlug: at(world, "book") },
        { bookSlug: "none" },
        {},
      ],
    }),
    writes("PATCH /api/library/collection/$id/items", {
      paths: (world) =>
        ["mine", "theirs"].map(
          (name) => `/api/library/collection/${cid(world, name)}/items`,
        ),
      bodies: (world) => [
        {
          slugs: ["hidden", "book", "other-book", "book"].map((slug) =>
            at(world, slug),
          ),
        },
        { slugs: ["none", 5] },
        { slugs: [] },
        { slugs: "x" },
        "null",
      ],
    }),
    audited("POST /api/library/collections", {
      paths: ["/api/library/collections"],
      bodies: [{ title: "New audited" }],
    }),
    audited("PATCH /api/library/collection/$id", {
      paths: mine,
      bodies: [{ title: "New name", description: "New" }],
    }),
    audited("DELETE /api/library/collection/$id", { paths: mine }),
    audited("POST /api/library/collection/$id/items", {
      paths: mineItems,
      bodies: (world) => [{ bookSlug: at(world, "to-report") }],
    }),
    audited("DELETE /api/library/collection/$id/items", {
      paths: mineItems,
      bodies: [{ bookSlug: "none" }],
    }),
    audited("PATCH /api/library/collection/$id/items", {
      paths: mineItems,
      bodies: [{ slugs: ["a", "b"] }],
    }),
  ],
};
