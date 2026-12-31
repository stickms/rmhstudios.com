import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = (world: World, name: string) =>
  `${world.ids.member}-bm-${name}`;

async function seedRows(world: World) {
  const { member, other } = world.ids;
  const folder = (name: string, userId: string, sortOrder: number) => ({
    id: at(world, name),
    userId,
    name: `Folder ${name} é`,
    sortOrder,
  });
  await put(world, "save_folder", [
    folder("f1", member, 1),
    folder("f2", member, 0),
    folder("theirs", other, 0),
    ...Array.from({ length: 20 }, (_, n) =>
      folder(`full-${n}`, world.ids.admin, n),
    ),
  ]);
  const save = (
    name: string,
    entityType: string,
    entityId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, `s-${name}`),
    userId: member,
    entityType,
    entityId,
    createdAt: ago(2),
    ...more,
  });
  const moment = new Date("2026-05-01T00:00:00Z");
  await put(world, "saved_item", [
    save("public", "rmhark", at(world, "p-public"), {
      folderId: at(world, "f1"),
      note: "100% sure_ly \\ good",
    }),
    save("long", "rmhark", at(world, "p-long")),
    save("warned", "rmhark", at(world, "p-warned"), { note: "Warned" }),
    save("locked", "rmhark", at(world, "p-locked")),
    save("private", "rmhark", at(world, "p-private")),
    save("deleted", "rmhark", at(world, "p-deleted")),
    save("blank", "rmhark", at(world, "p-blank")),
    save("build", "build", at(world, "b-public"), {
      folderId: at(world, "f2"),
    }),
    save("hidden-build", "build", at(world, "b-private")),
    save("song", "song", "a-song"),
    save("theirs", "news", "n1", { userId: other }),
    // More than a page, many of one moment.
    ...Array.from({ length: 33 }, (_, n) =>
      save(`a${n}`, "listing", `l${n}`, { createdAt: moment }),
    ),
  ]);
}

async function restore(world: World) {
  const { member, other, admin, banned } = world.ids;
  const readers = [member, other, admin, banned];
  // Its own rows and what a request made. Other domains save things for these members too.
  for (const table of ["saved_item", "save_folder"])
    await world.db.query(
      `delete from ${table} where "userId" = any($1) and (id like '%-bm-%' or id ~ '^c[0-9a-z]{24}$')`,
      [readers],
    );
  await world.db.query(`delete from sync_tombstone where "userId" = any($1)`, [
    readers,
  ]);
  await seedRows(world);
}

const rows = () => [
  {
    text: `select "userId", "entityType", "entityId", "folderId", note from saved_item order by 1, 2, 3`,
  },
  {
    text: `select "userId", name, "sortOrder" from save_folder order by 1, 3, 2`,
  },
  {
    text: `select "userId", kind, "entityId" from sync_tombstone order by 1, 3`,
  },
];

export const bookmarks: Domain = {
  name: "bookmarks",
  async seed(world) {
    const { member, other } = world.ids;
    const post = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(world, `p-${name}`),
      userId: other,
      content: `Saved   ${name}\n post`,
      createdAt: ago(30),
      updatedAt: new Date(),
      ...more,
    });
    await put(world, "rmheet", [
      post("public"),
      post("long", { content: `${"é".repeat(99)}👍 and more` }),
      post("warned", { contentWarning: " spiders ", isSensitive: true }),
      post("locked", { unlockPrice: 5 }),
      post("private", { audience: "PRIVATE" }),
      post("deleted", { deletedAt: new Date() }),
      post("blank", { content: "  " }),
    ]);
    const build = (name: string, visibility: string) => ({
      id: at(world, `b-${name}`),
      userId: other,
      slug: at(world, `b-${name}`),
      title: `Build <${name}>`,
      description: "",
      visibility,
      thumbnailUrl: name === "public" ? "/t.png" : null,
      updatedAt: new Date(),
    });
    await put(world, "user_build", [
      build("public", "PUBLIC"),
      build("private", "PRIVATE"),
    ]);
    await seedRows(world);
    return { member };
  },
  cases: [
    {
      endpoint: "GET /api/saves",
      paths: (world) =>
        [
          "",
          "folder=default",
          `folder=${at(world, "f1")}`,
          `folder=${at(world, "theirs")}`,
          "folder=",
          "type=rmhark",
          "type=build",
          "type=none",
          "q=100%25",
          "q=sure_",
          "q=%5C",
          "q=+WARNED+",
          "q=nothing",
          `cursor=${at(world, "s-a9")}`,
          `cursor=${at(world, "s-a9")}&type=rmhark`,
          `cursor=${at(world, "s-theirs")}`,
          "cursor=nothing",
          "q=a&q=b",
        ].map((q) => `/api/saves?${q}`),
    },
    {
      endpoint: "POST /api/saves",
      paths: ["/api/saves"],
      bodies: (world) => [
        { entityType: "news", entityId: "n2" },
        {
          entityType: "rmhark",
          entityId: at(world, "p-public"),
          folderId: at(world, "f2"),
        },
        {
          entityType: "rmhark",
          entityId: at(world, "p-public"),
          folderId: null,
        },
        { entityType: "rmhark", entityId: at(world, "p-public") },
        { entityType: "rmhark", entityId: at(world, "p-private") },
        { entityType: "rmhark", entityId: at(world, "p-deleted") },
        {
          entityType: "news",
          entityId: "n3",
          folderId: at(world, "theirs"),
        },
        { entityType: "nothing", entityId: "n" },
        { entityType: "news", entityId: "" },
        { entityType: "news", entityId: "n", folderId: "" },
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/saves",
      paths: ["/api/saves"],
      bodies: (world) => [
        { entityType: "rmhark", entityId: at(world, "p-public") },
        { entityType: "rmhark", entityId: "never-saved" },
        { entityType: "build", entityId: at(world, "b-public") },
        { entityType: "news", entityId: "n1" },
        {},
      ],
      before: restore,
      rows,
    },
    { endpoint: "GET /api/saves/folders", paths: ["/api/saves/folders"] },
    {
      endpoint: "POST /api/saves/folders",
      paths: ["/api/saves/folders"],
      bodies: [
        { name: "  New " },
        { name: " " },
        { name: "x".repeat(41) },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "PATCH /api/saves/folders/$id",
      paths: (world) =>
        [at(world, "f1"), at(world, "theirs"), "nothing"].map(
          (id) => `/api/saves/folders/${id}`,
        ),
      bodies: [
        { name: " Renamed " },
        { sortOrder: 7 },
        { name: "Both", sortOrder: 0 },
        { sortOrder: 1001 },
        { name: "" },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/saves/folders/$id",
      paths: (world) =>
        [at(world, "f1"), at(world, "theirs"), "nothing"].map(
          (id) => `/api/saves/folders/${id}`,
        ),
      before: restore,
      rows,
    },
    {
      endpoint: "PUT /api/saves/note",
      paths: ["/api/saves/note"],
      bodies: (world) => [
        { entityType: "song", entityId: "a-song", note: "  Mine é " },
        { entityType: "song", entityId: "a-song", note: null },
        { entityType: "song", entityId: "a-song", note: "  " },
        { entityType: "news", entityId: "n1", note: "not mine" },
        { entityType: "thing", entityId: "x", note: "a" },
        {
          entityType: "rmhark",
          entityId: at(world, "p-public"),
          note: "x".repeat(501),
        },
        { entityType: "song", entityId: "a-song" },
      ],
      before: restore,
      rows,
    },
  ],
};
