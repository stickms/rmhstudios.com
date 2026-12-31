import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

/** Ten characters, the run's own. */
const id = (world: World, name: string) =>
  `${name}${world.ids.member.toLowerCase().replace(/[^a-z0-9]/g, "")}`.slice(
    0,
    4,
  ) + world.ids.member.slice(-6).toLowerCase();
const OLD = "2026-01-02T03:04:05.678Z";
const everyone = ({ ids }: World) => [
  ids.member,
  ids.other,
  ids.admin,
  ids.banned,
];

const words = Array.from({ length: 30 }, (_, i) => `word ${i} 🎲`).join("\n");
const full = {
  kind: "words",
  title: "  A title  ",
  header: "BINGO",
  text: "a, B, c, A, d, e",
  size: 3,
  free: false,
  freeText: "free!",
  cards: 12,
  accent: "#00FF00",
  goal: "full",
  seed: "abc123",
};

async function reset(world: World) {
  const { db, ids } = world;
  await db.query('delete from bingo_set where "userId" = any($1)', [
    everyone(world),
  ]);
  const set = (
    name: string,
    userId: string,
    visibility: string,
    setup: unknown,
    more: Record<string, unknown> = {},
  ) => ({
    id: id(world, name),
    userId,
    title: name,
    visibility,
    setup,
    updatedAt: OLD,
    ...more,
  });
  await insert(db, "bingo_set", [
    set("mine", ids.member, "PRIVATE", { seed: "s1", text: words }),
    set("b75s", ids.member, "PUBLIC", { kind: "balls75", seed: "q9" }),
    set("b90s", ids.member, "PUBLIC", {
      kind: "balls90",
      seed: "zz",
      cards: 3,
      accent: "nope",
      size: "3",
    }),
    set("shrt", ids.other, "PUBLIC", { seed: "s2", text: "one\ntwo" }),
    set("publ", ids.other, "PUBLIC", {
      seed: "s3",
      size: 4,
      text: words,
      header: "PLAY",
      free: false,
    }),
    set("unls", ids.other, "UNLISTED", { seed: "s4", size: 3, text: words }),
    set("invt", ids.other, "INVITED", { seed: "s5", text: words }),
    set("edit", ids.other, "PRIVATE", { seed: "s6", text: words }),
    set("priv", ids.other, "PRIVATE", { seed: "s7", text: words }),
    set("hidn", ids.other, "PUBLIC", { seed: "s8" }, { hidden: true }),
    set("bann", ids.banned, "PUBLIC", { kind: "balls75", seed: "s9" }),
  ]);
  await insert(db, "bingo_set_member", [
    { setId: id(world, "invt"), userId: ids.member, editor: false },
    { setId: id(world, "edit"), userId: ids.member, editor: true },
    { setId: id(world, "priv"), userId: ids.member, editor: false },
    { setId: id(world, "hidn"), userId: ids.member, editor: true },
    { setId: id(world, "mine"), userId: ids.other, editor: false },
    { setId: id(world, "mine"), userId: ids.admin, editor: true },
  ]);
}

const rows = (world: World) =>
  [
    `select title, "userId", visibility, hidden, setup, "updatedAt" > now() - interval '1 minute' as touched
      from bingo_set where "userId" = any($1) order by "userId", title, setup::text`,
    `select m."userId", s.title, m.editor from bingo_set_member m join bingo_set s on s.id = m."setId"
      where s."userId" = any($1) order by s.title, m."userId"`,
  ].map((text) => ({ text, values: [everyone(world)] }));

const NAMES = [
  "mine",
  "b90s",
  "publ",
  "unls",
  "invt",
  "edit",
  "priv",
  "hidn",
  "bann",
];
const each =
  (tail = "") =>
  (world: World) => [
    ...NAMES.map((name) => `/api/toolbox/bingo-sets/${id(world, name)}${tail}`),
    `/api/toolbox/bingo-sets/nothing${tail}`,
  ];
const read = (endpoint: string, paths: Case["paths"]): Case => ({
  endpoint,
  paths,
  before: reset,
});
const write = (
  endpoint: string,
  paths: Case["paths"],
  bodies: Case["bodies"],
): Case => ({
  endpoint,
  paths,
  ...(bodies ? { bodies } : {}),
  before: reset,
  rows,
});

export const bingo: Domain = {
  name: "bingo",
  cases: [
    read("GET /api/toolbox/bingo-sets", ["/api/toolbox/bingo-sets"]),
    {
      ...write("POST /api/toolbox/bingo-sets", ["/api/toolbox/bingo-sets"], [
        { setup: full },
        { setup: { ...full, kind: "balls75", size: 5, free: false } },
        { setup: { ...full, kind: "balls90" } },
        { setup: { ...full, size: 2 } },
        { setup: { ...full, accent: "#12" } },
        { setup: { ...full, seed: "A" } },
        { setup: { ...full, cards: 0 } },
        { setup: { ...full, title: "x".repeat(81) } },
        {},
      ]),
      unstable: ["id"],
    },
    read("GET /api/toolbox/bingo-sets/public", (world) => [
      "/api/toolbox/bingo-sets/public",
      `/api/toolbox/bingo-sets/public?cursor=${id(world, "publ")}`,
      `/api/toolbox/bingo-sets/public?cursor=${id(world, "priv")}`,
      "/api/toolbox/bingo-sets/public?cursor=nothing",
      "/api/toolbox/bingo-sets/public?cursor=",
      "/api/toolbox/bingo-sets/public?cursor=12345678901",
    ]),
    read("GET /api/toolbox/bingo-sets/$id", (world) => [
      ...each()(world),
      `/api/toolbox/bingo-sets/${id(world, "mine")}?since=${Date.parse(OLD)}-owner-2`,
      `/api/toolbox/bingo-sets/${id(world, "publ")}?since=old`,
    ]),
    write("PUT /api/toolbox/bingo-sets/$id", each(), [
      { setup: full, base: OLD },
      { setup: full, base: "2026-01-01T00:00:00Z" },
      { setup: full, base: "2099-01-01T00:00:00.000Z" },
      { setup: full, base: "2026-02-30T00:00:00Z" },
      { setup: full, base: "2026-01-02T03:04:05.678+00:00" },
      { setup: full },
    ]),
    write("PATCH /api/toolbox/bingo-sets/$id", each(), [
      { visibility: "PUBLIC" },
      { visibility: "PRIVATE" },
      { visibility: "public" },
    ]),
    write("DELETE /api/toolbox/bingo-sets/$id", each(), undefined),
    read("GET /api/toolbox/bingo-sets/$id/people", each("/people")),
    write("DELETE /api/toolbox/bingo-sets/$id/people", each("/people"), (world) => [
      { userId: world.ids.member },
      { userId: world.ids.other },
      { userId: "nothing" },
      {},
    ]),
  ],
};
