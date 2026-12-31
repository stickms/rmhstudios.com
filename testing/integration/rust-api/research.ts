import Redis from "ioredis";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

/** Ids of this run's rows: lower case and digits, as a watch's id has to be. */
const tail = ({ ids }: World) =>
  ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(0, 16);
const at = (world: World, name: string) => `${name}${tail(world)}`;

/** Fixed moments, so that rows put back are the same rows. */
const moment = (day: number, ms = 0) =>
  new Date(Date.UTC(2026, 0, day, 12, 0, 0, ms)).toISOString();

const cite = (id: string, title: string, more: object = {}) => ({
  id,
  title,
  authors: ["Jennifer A. Doudna", "É. Charpentier"],
  moreAuthors: false,
  year: 2012,
  date: null,
  type: "article",
  venue: "Science",
  publisher: null,
  biblio: { volume: "337", issue: null, firstPage: "816", lastPage: null },
  ids: { openalex: id, doi: null, pmid: null, pmcid: null, arxiv: null },
  url: null,
  ...more,
});

/** The member's library, `other`'s and `admin`'s, with their highlights and watches, as they were. */
async function library(world: World) {
  const { member, other, admin } = world.ids;
  const owners = [member, other, admin];
  // The harness keeps the row of its session that is due: on a database used before, it is an earlier run's member's.
  await world.db.query(
    `update session set "userId" = $1 where id = 'rust-due'`,
    [member],
  );
  await world.db.query(
    `delete from research_saved_work where "userId" = any($1)`,
    [owners],
  );
  await world.db.query(`delete from research_watch where "userId" = any($1)`, [
    owners,
  ]);
  const work = (
    name: string,
    userId: string,
    workId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    userId,
    workId,
    title: `Paper ${name}`,
    authors: "J. Doudna, É. Charpentier",
    year: 2012,
    venue: "Science",
    doi: null,
    fieldId: 13,
    citation: cite(workId, `Paper ${name}`),
    tags: [],
    note: "",
    status: "to_read",
    createdAt: moment(1),
    updatedAt: moment(2),
    ...more,
  });
  await insert(world.db, "research_saved_work", [
    work("w1", member, "W100", {
      title: 'A "quoted" title 👍 100%_\\',
      tags: ["ML", "Machine learning", "é"],
      note: "read <this>\nsoon",
      status: "reading",
      lastPage: 3,
      doi: "10.1/x",
    }),
    work("w2", member, "W200", { title: "alpha", tags: ["ml"], year: null }),
    work("w3", member, "W300", {
      title: "Alpha",
      tags: ["ML"],
      year: null,
      venue: null,
      fieldId: null,
      status: "done",
    }),
    // A citation that is no record is made again from the columns.
    work("w4", member, "pmid:44", {
      title: "Zeta",
      citation: { nothing: true },
      doi: "10.2/y",
      year: 1999,
      createdAt: moment(3),
      updatedAt: moment(3, 5),
    }),
    work("w5", member, "W500", {
      title: "Beta",
      citation: [1],
      year: 2020,
      tags: null,
      createdAt: moment(3),
      updatedAt: moment(3, 5),
    }),
    work("w6", member, "W600", {
      title: "alpha",
      // Arrays are objects to `isCiteRecord`; more keys stay.
      citation: cite("W600", "alpha", {
        biblio: [],
        extra: { "2": 1, a: 1e21 },
      }),
      createdAt: moment(1),
      updatedAt: moment(4),
    }),
    work("o1", other, "W100", { tags: ["theirs"], note: "private" }),
    work("o2", other, "W900"),
    ...Array.from({ length: 33 }, (_, n) =>
      work(`a${n}`, admin, `W${1000 + n}`, {
        title: `T${n % 7}`,
        year: n % 5 ? 2000 + (n % 3) : null,
        tags: [`t${n % 4}`, "all"],
        createdAt: moment(1 + (n >> 2)),
        updatedAt: moment(1 + (n >> 2)),
      }),
    ),
  ]);
  const mark = (
    name: string,
    userId: string,
    savedWork: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    userId,
    savedWorkId: at(world, savedWork),
    page: 2,
    startOffset: 10,
    endPage: 2,
    endOffset: 20,
    exact: `Said “${name}” 👍`,
    prefix: "before ",
    suffix: " after",
    section: null,
    origin: "member",
    tag: "none",
    note: "",
    createdAt: moment(5),
    updatedAt: moment(5),
    ...more,
  });
  await insert(world.db, "research_highlight", [
    mark("h1", member, "w1", { tag: "finding", note: "yes", section: "Intro" }),
    mark("h2", member, "w1", { page: 1, origin: "passage", tag: "strange" }),
    mark("h3", member, "w1", { createdAt: moment(4), origin: "other" }),
    mark("h4", member, "w1"),
    mark("h5", member, "w2"),
    mark("ho", other, "o1", { note: "theirs" }),
  ]);
  const watch = (
    name: string,
    userId: string,
    picks: string,
    names: unknown,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    userId,
    picks,
    names,
    email: true,
    sentIds: [],
    createdAt: moment(1),
    ...more,
  });
  await insert(world.db, "research_watch", [
    watch("v1", member, "T1,crispr", [
      { kind: "topic", id: "T1", name: "Gene “editing”", more: 1 },
      { kind: "keyword", id: "crispr", name: "CRISPR" },
    ]),
    watch("v2", member, "T2, T2 ,gene-drive", [], {
      email: false,
      lastRunAt: moment(6, 7),
    }),
    watch("v3", member, "NOT A PICK", { kind: "topic" }),
    watch("v4", member, "a1,b2,c3,d4", [{ kind: "author", id: "x" }]),
    watch("vo", other, "T9", [{ kind: "topic", id: "T9", name: "Theirs" }]),
  ]);
}

const cursor = (...parts: unknown[]) =>
  Buffer.from(JSON.stringify(parts)).toString("base64url");

/** Every row of the three tables that a write of this run's members could touch. A time just set is only said to be so. */
const rows = ({ ids }: World) =>
  ["research_saved_work", "research_highlight", "research_watch"].map(
    (table) => ({
      text: `select (to_jsonb(t) - 'updatedAt') as row ${
        table === "research_watch"
          ? ""
          : `, case when t."updatedAt" > now() - interval '1 hour' and t."updatedAt" <= now() + interval '1 minute' then 'now' else t."updatedAt"::text end as updated`
      } from ${table} t where "userId" = any($1) order by id`,
      values: [[ids.member, ids.other, ids.admin, ids.banned]],
    }),
  );

const write = { before: library, rows };

let redis: Redis | undefined;
const SOURCES = ["openalex", "crossref", "arxiv", "wikidata"];
/** What the Node servers would have counted: two indexes resting or once resting, and the day's credits. */
async function counted(
  spent: unknown,
  low: unknown,
  limit: unknown,
  out: unknown,
) {
  if (!process.env.REDIS_URL) return;
  redis ??= new Redis(process.env.REDIS_URL);
  const day = new Date().toISOString().slice(0, 10).replaceAll("-", "");
  const keys: Record<string, unknown> = {
    [`rr:oa:b:${day}:spent`]: spent,
    [`rr:oa:b:${day}:low`]: low,
    [`rr:oa:b:${day}:limit`]: limit,
    "rr:oa:b:out": out,
    [`rr:src:${SOURCES[0]}:cool`]: 4102444800000,
    [`rr:src:${SOURCES[0]}:ok`]: 1767225600123,
    [`rr:src:${SOURCES[1]}:cool`]: 1000,
    [`rr:src:${SOURCES[2]}:ok`]: "0",
    [`rr:src:${SOURCES[3]}:ok`]: "no number",
    [`rr:src:${SOURCES[3]}:cool`]: "",
  };
  for (const [key, value] of Object.entries(keys))
    if (value === null) await redis.del(key);
    else await redis.set(key, String(value), "PX", 600_000);
}

const BUDGETS = [
  [null, null, null, null],
  [500, null, null, null],
  [501, null, null, null],
  [100, 250, null, null],
  [9_600, null, 10_000, null],
  [20, 40, 1000, null],
  [0, null, 0, null],
  ["", "", "", null],
  [1, null, null, JSON.stringify({ until: 4102444800000, scope: "paid" })],
  [1, null, null, JSON.stringify({ until: 5, scope: "all" })],
  [1, null, null, "not json"],
] as const;

export const research: Domain = {
  name: "research",
  async seed(world) {
    await library(world);
    const metric = (
      authorId: string,
      r: number,
      more: Record<string, unknown> = {},
    ) => ({
      authorId,
      name: `Researcher ${authorId} é`,
      institution: "ETH",
      fieldId: 17,
      works: 40,
      citations: 900,
      h: 12,
      r,
      status: "done",
      progressDone: 40,
      progressTotal: 40,
      requestedAt: "2020-01-01T00:00:00Z",
      computedAt: moment(7, 3),
      updatedAt: moment(7),
      ...more,
    });
    await insert(world.db, "research_author_metric", [
      metric("A900000001", 30, {
        state: {
          authorId: "A900000001",
          status: "done",
          progress: { done: 40, total: 40 },
          r: 30,
          h: 11,
          core: [{ id: "W1", score: 30.5, title: "é" }],
          totals: { raw: 1, live: 0.1, carried: 1e21, score: 2 },
          reach: [],
          computedAt: "2020-01-01T00:00:00.000Z",
          error: "old",
          metric: "r2",
          reachFrom: 3,
          "10": "index keys come first",
        },
      }),
      metric("A900000002", 30, {
        fieldId: null,
        citations: 900,
        institution: null,
        h: null,
        computedAt: null,
      }),
      metric("A900000003", 30, { fieldId: 36, citations: 1000 }),
      metric("A900000004", 5, {
        status: "failed",
        error: "something long ago",
        h: null,
        state: { waitingUntil: null },
      }),
      metric("A900000005", 0, { status: "queued", error: "allowance" }),
      metric("A900000006", 0, { status: "running", error: "", state: null }),
      metric("A900000007", 1, { fieldId: 99 }),
      ...Array.from({ length: 30 }, (_, n) =>
        metric(`A8000000${String(n).padStart(2, "0")}`, n % 4, {
          citations: n % 3,
          fieldId: 11 + (n % 26),
        }),
      ),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/research/library",
      paths: (world) => {
        const id = at(world, "w3");
        const queries = [
          "",
          "sort=added",
          "sort=updated",
          "sort=year",
          "sort=title",
          "limit=1",
          "limit=2&sort=added",
          "limit=2&sort=updated",
          "limit=2&sort=year",
          "limit=2&sort=title",
          `sort=added&limit=2&cursor=${cursor("added", moment(3), at(world, "w5"))}`,
          `limit=2&cursor=${cursor("updated", moment(3, 5), at(world, "w5"))}`,
          `sort=year&cursor=${cursor("year", 2012, id)}`,
          `sort=year&cursor=${cursor("year", null, id)}`,
          `sort=title&cursor=${cursor("title", "alpha", id)}`,
          `sort=title&cursor=${cursor("title", "", "0")}`,
          `sort=year&cursor=${cursor("year", 1.5, id)}`,
          `sort=year&cursor=${cursor("year", "2012", id)}`,
          `sort=title&cursor=${cursor("title", 1, id)}`,
          `cursor=${cursor("added", moment(3), id)}`,
          `cursor=${cursor("updated", moment(3), "a b")}`,
          `cursor=${cursor("updated", 5, id)}`,
          `cursor=${cursor("updated", moment(3))}`,
          "cursor=%3D%3D",
          "cursor=A",
          "cursor=_w",
          "cursor=",
          `cursor=${"x".repeat(4001)}`,
          "q=alpha",
          "q=ALPHA&sort=title",
          "q=%25",
          "q=_",
          "q=%5C",
          "q=soon",
          "q=%C3%A9",
          "q=%20",
          `q=${"x".repeat(201)}`,
          "tag=ML",
          "tag=ml",
          "tag=%20Machine%20%20learning%20",
          "tag=e%CC%81",
          "tag=nothing",
          "tag=",
          `tag=${"x".repeat(41)}`,
          "tag=a%01b",
          "status=reading",
          "status=done",
          "status=never",
          "field=13",
          "field=17&status=to_read",
          "field=10",
          "field=",
          "sort=best",
          "limit=0",
          "limit=50",
          "limit=51",
          "limit=x",
          "tag=all&sort=year&limit=7&q=T",
        ];
        return queries.map((query) => `/api/research/library?${query}`);
      },
    },
    {
      endpoint: "GET /api/research/library/item",
      paths: [
        "W100",
        "w100",
        "%20W600%20",
        "pmid:44",
        "PMID:44",
        "W500",
        "W900",
        "W12345",
        "W1",
        "doi:10.1/x",
        "",
      ]
        .map((id) => `/api/research/library/item?id=${id}`)
        .concat("/api/research/library/item"),
    },
    {
      endpoint: "PATCH /api/research/library/item",
      ...write,
      paths: ["/api/research/library/item"],
      bodies: [
        { id: "w100" },
        {
          id: "W100",
          tags: ["ml", "ML", " New  Tag ", "é", "MACHINE LEARNING"],
        },
        { id: "W200", tags: ["machine learning"] },
        { id: "W200", tags: [] },
        { id: "W100", note: "  kept 👍 \n", status: "done", lastPage: 100000 },
        { id: "W100", note: "", lastPage: null },
        { id: "W900", note: "theirs for the member" },
        { id: "W900" },
        { id: "W12345", tags: ["x"] },
        { id: "W100", tags: null },
        { id: "W100", tags: [""] },
        { id: "W100", tags: ["x".repeat(41)] },
        { id: "W100", tags: Array.from({ length: 21 }, () => "a") },
        { id: "W100", tags: [1] },
        { id: "W100", note: "x".repeat(4001) },
        { id: "W100", note: null },
        { id: "W100", status: "no" },
        { id: "W100", lastPage: 0 },
        { id: "W100", lastPage: 1.5 },
        { id: "W100", lastPage: "3" },
        { id: "doi:1" },
        { note: "x" },
        [],
        "not json",
      ],
    },
    {
      endpoint: "DELETE /api/research/library/item",
      ...write,
      paths: ["w100", "pmid:44", "W900", "W12345", "bad", ""].map(
        (id) => `/api/research/library/item?id=${id}`,
      ),
    },
    {
      endpoint: "GET /api/research/highlights",
      paths: ["W100", "w200", "W300", "W900", "W12345", "bad", ""]
        .map((work) => `/api/research/highlights?work=${work}`)
        .concat("/api/research/highlights"),
    },
    {
      endpoint: "PATCH /api/research/highlights",
      ...write,
      paths: ["/api/research/highlights"],
      bodies: (world: World) => {
        const id = at(world, "h1");
        return [
          { id },
          { id, note: "  again \n", tag: "method" },
          { id, note: "" },
          { id, tag: "none" },
          { id: at(world, "ho"), note: "not mine" },
          { id: at(world, "ho") },
          { id: "nothing", tag: "question" },
          { id, tag: "strange" },
          { id, note: "x".repeat(4001) },
          { id: "a-b" },
          { id: "x".repeat(41) },
          { id: "" },
          {},
        ];
      },
    },
    {
      endpoint: "DELETE /api/research/highlights",
      ...write,
      paths: (world) =>
        [at(world, "h1"), at(world, "ho"), "nothing", "a-b", ""].map(
          (id) => `/api/research/highlights?id=${id}`,
        ),
    },
    {
      endpoint: "GET /api/research/watches",
      before: library,
      paths: ["/api/research/watches"],
    },
    {
      endpoint: "PATCH /api/research/watches/item",
      ...write,
      paths: ["/api/research/watches/item"],
      bodies: (world: World) => {
        const id = at(world, "v1");
        return [
          { id, email: false },
          { id: `  ${at(world, "v2")} `, email: true },
          { id: at(world, "vo"), email: false },
          { id: "nothingatall", email: true },
          { id, email: "false" },
          { id },
          { id: "short", email: true },
          { id: id.toUpperCase(), email: true },
          { email: true },
        ];
      },
    },
    {
      endpoint: "DELETE /api/research/watches/item",
      ...write,
      paths: (world) =>
        [at(world, "v1"), at(world, "vo"), "nothingatall", "short", ""].map(
          (id) => `/api/research/watches/item?id=${id}`,
        ),
    },
    {
      endpoint: "GET /api/research/register",
      paths: [
        "",
        "page=2",
        "page=50",
        "page=51",
        "page=0",
        "page=",
        "field=17",
        "field=36",
        "field=11&page=1",
        "field=26",
        "field=10",
        "field=x",
      ].map((query) => `/api/research/register?${query}`),
    },
    {
      endpoint: "GET /api/research/r-index",
      paths: [
        "A900000001",
        "a900000001",
        "https://openalex.org/A900000001",
        "A900000002",
        "A900000004",
        "A900000005",
        "A900000006",
        "A1",
        "W900000001",
        "A9000000010000000000000000000",
        "orcid:0000-0000-0000-0000",
        "A",
        "a%20b",
        "%3Cx",
        "",
      ]
        .map((id) => `/api/research/r-index?id=${id}`)
        .concat("/api/research/r-index"),
    },
    ...BUDGETS.map(([spent, low, limit, out]): Case => ({
      endpoint: "GET /api/research/sources",
      fresh: true,
      before: () => counted(spent, low, limit, out),
      paths: ["/api/research/sources"],
      readers: spent === null ? undefined : ["nobody", "member"],
    })),
  ],
};
