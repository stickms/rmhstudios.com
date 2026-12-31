import type { Case, Domain, World } from "./cases";
import { ago, put } from "./put";

const at = (world: World, name: string) => `${world.ids.member}-pl-${name}`;
const handle = (world: World, name: string) =>
  `${name}_${world.ids.member.replace(/[^a-z0-9]/gi, "").slice(-8)}`.toLowerCase();

async function seedRows(world: World) {
  const { member, other, admin } = world.ids;
  let moment = 0;
  const list = (name: string, userId: string, more = {}) => ({
    id: at(world, name),
    userId,
    name: `List ${name}`,
    itemCount: 0,
    createdAt: ago(9),
    // Each its own moment: Node asks for no order among the rest.
    updatedAt: new Date(Date.UTC(2026, 2, 1, 0, 0, (moment += 1))),
    ...more,
  });
  await put(world, "playlist", [
    list("mine", member, { itemCount: 3, updatedAt: new Date("2026-04-01Z") }),
    list("shared", other, { itemCount: 1 }),
    list("theirs", other),
    list("music", member, { kind: "music" }),
    list("full", member, { itemCount: 499 }),
    list("tie-b", member),
    list("tie-a", member),
    list("crowded", member),
    ...Array.from({ length: 100 }, (_, n) => list(`a${n}`, admin)),
  ]);
  const item = (playlist: string, n: number) => ({
    id: at(world, `${playlist}-item-${n}`),
    playlistId: at(world, playlist),
    position: n === 2 ? 1 : n,
    externalId: `ext-${n}`,
    title: `Video ${n} é`,
    subtitle: n ? "by someone" : null,
    durationMs: n ? n * 1000 : null,
    createdAt: new Date(Date.UTC(2026, 0, 1, 0, 3 - n)),
  });
  await put(world, "playlist_item", [
    item("mine", 0),
    item("mine", 1),
    item("mine", 2),
    item("shared", 0),
  ]);
  const share = (playlist: string, userId: string, days: number) => ({
    id: at(world, `${playlist}-${userId}`),
    playlistId: at(world, playlist),
    userId,
    createdAt: ago(days),
  });
  await put(world, "playlist_collaborator", [
    share("shared", member, 2),
    share("shared", admin, 3),
    share("mine", other, 1),
    ...Array.from({ length: 10 }, (_, n) =>
      share("crowded", at(world, `p${n}`), 1),
    ),
  ]);
}

async function restore(world: World) {
  const { member, other, admin, banned } = world.ids;
  // Its own rows and what a request made. Other domains have lists of these members too.
  await world.db.query(
    `delete from playlist where "userId" = any($1) and (id like '%-pl-%' or id ~ '^c[0-9a-z]{24}$')`,
    [[member, other, admin, banned]],
  );
  await seedRows(world);
}

const rows = () => [
  {
    text: `select id, "userId", name, kind, "itemCount", "updatedAt" from playlist order by "userId", name, id`,
  },
  {
    text: `select "playlistId", position, "externalId", title, subtitle, thumbnail, url, "durationMs" from playlist_item order by 1, 2, 3`,
  },
  {
    text: `select "playlistId", "userId" from playlist_collaborator order by 1, 2`,
  },
];

const PLAYLISTS = ["mine", "shared", "theirs", "music", "full"];
const paths =
  (tail: string, names: string[] = PLAYLISTS) =>
  (world: World) =>
    [...names.map((name) => at(world, name)), "nothing"].map(
      (id) => `/api/playlists/${id}${tail}`,
    );

const write = (
  endpoint: string,
  to: Case["paths"],
  bodies?: Case["bodies"],
): Case => ({ endpoint, paths: to, bodies, before: restore, rows });

const video = { externalId: "new-1", title: "A video" };

export const playlists: Domain = {
  name: "playlists",
  async seed(world) {
    await put(
      world,
      "user",
      ["plain", ...Array.from({ length: 10 }, (_, n) => `p${n}`)].map(
        (name) => ({
          id: at(world, name),
          name: `Person ${name}`,
          email: `${at(world, `pl-${name}`)}@rust.test`,
          handle: handle(world, name),
          updatedAt: new Date(),
        }),
      ),
    );
    await seedRows(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/playlists", paths: ["/api/playlists"] },
    write(
      "POST /api/playlists",
      ["/api/playlists"],
      [
        { name: "  New é " },
        { name: "   " },
        { name: "a", kind: "video" },
        { name: "a", kind: "music" },
        { name: "x".repeat(101) },
        { name: "" },
        {},
      ],
    ),
    { endpoint: "GET /api/playlists/$id", paths: paths("") },
    write("PATCH /api/playlists/$id", paths(""), [
      { name: " Renamed " },
      { name: "" },
      {},
    ]),
    write("DELETE /api/playlists/$id", paths("")),
    write("POST /api/playlists/$id/items", paths("/items"), [
      video,
      {
        ...video,
        subtitle: "s",
        thumbnail: null,
        url: "u".repeat(1000),
        durationMs: 0,
      },
      { ...video, externalId: "ext-1" },
      { ...video, durationMs: -1 },
      { ...video, durationMs: 1.5 },
      { ...video, url: "u".repeat(1001) },
      { title: "no id" },
    ]),
    write("POST /api/playlists/$id/items/bulk", paths("/items/bulk"), [
      {
        items: [
          video,
          { ...video, externalId: "ext-0" },
          video,
          { externalId: "new-2", title: "Two", durationMs: null },
          { externalId: "new-3", title: "Three" },
        ],
      },
      { items: [{ ...video, externalId: "ext-0" }] },
      { items: [] },
      {
        items: Array.from({ length: 201 }, (_, n) => ({
          ...video,
          externalId: `${n}`,
        })),
      },
      { items: [{}] },
    ]),
    write("DELETE /api/playlists/$id/items/$itemId", (world) =>
      [
        ["mine", "mine-item-1"],
        ["shared", "shared-item-0"],
        // An item of another list.
        ["mine", "shared-item-0"],
        ["theirs", "mine-item-0"],
        ["mine", "nothing"],
      ].map(
        ([list, item]) =>
          `/api/playlists/${at(world, list!)}/items/${at(world, item!)}`,
      ),
    ),
    {
      endpoint: "GET /api/playlists/$id/collaborators",
      paths: paths("/collaborators"),
    },
    write(
      "POST /api/playlists/$id/collaborators",
      paths("/collaborators", ["mine", "shared", "crowded", "music"]),
      (world) => [
        { handle: ` @${handle(world, "plain").toUpperCase()} ` },
        { handle: handle(world, "p0") },
        { handle: "nobody_has_this" },
        { handle: "no" },
        { handle: "x".repeat(22) },
        { handle: 3 },
        {},
      ],
    ),
    write("DELETE /api/playlists/$id/collaborators/$userId", (world) =>
      [
        ["mine", world.ids.other],
        ["mine", world.ids.admin],
        ["shared", world.ids.member],
        ["nothing", world.ids.other],
      ].map(
        ([list, user]) =>
          `/api/playlists/${at(world, list!)}/collaborators/${user}`,
      ),
    ),
  ],
};
