import { createHash } from "node:crypto";
import type { Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string) => `${ids.member}-t-${name}`;
const sha = (n: number) => createHash("sha1").update(`tf2-${n}`).digest("hex");
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
/** A moment an autosave folds into, the same for both servers. */
const recent = new Date(Date.now() - 1000).toISOString();

/** The blobs of the seed: an ordinary one, a large material and texture, and one nobody has uploaded. */
const SIZES = [100, 70_000, 5 * 1024 * 1024, 7, 4 * 1024 * 1024];

const hud = (world: World, name: string, more: Record<string, unknown>) => ({
  id: id(world, name),
  ownerId: world.ids.member,
  slug: `${id(world, name)}-slug`.toLowerCase(),
  title: `Hud ${name}`,
  description: "",
  tags: [],
  visibility: "PUBLIC",
  baseCommit: "abc",
  latestVersion: 1,
  createdAt: day(1),
  updatedAt: day(2),
  ...more,
});

const loadout = (
  world: World,
  name: string,
  more: Record<string, unknown>,
) => ({
  id: id(world, name),
  ownerId: world.ids.member,
  slug: `${id(world, name)}-lslug`.toLowerCase(),
  title: `Loadout ${name}`,
  description: "",
  tfClass: "scout",
  slots: {},
  itemIds: [],
  visibility: "PUBLIC",
  createdAt: day(1),
  updatedAt: day(2),
  ...more,
});

const manifest = (...entries: unknown[]) => entries;
const file = (path: string, n: number) => ({
  path,
  sha1: sha(n),
  size: SIZES[n],
});

/** Puts back what the writes change. */
async function reset(world: World) {
  const { db, ids } = world;
  const writers = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(
    `delete from tf2_hud where title like 'tw%' or id like '%-t-tw-%'`,
  );
  await db.query(
    `delete from tf2_loadout where title like 'tw%' or id like '%-t-tw-%'`,
  );
  await db.query(`delete from tf2_hud_user_blob where "userId" = any($1)`, [
    writers,
  ]);
  await insert(
    db,
    "tf2_hud_user_blob",
    [0, 1, 2, 4].map((n) => ({ userId: ids.member, sha1: sha(n) })),
  );
  await insert(db, "tf2_hud_user_blob", [{ userId: ids.other, sha1: sha(3) }]);
  const src = (
    name: string,
    owner: string,
    more: Record<string, unknown> = {},
  ) =>
    hud(world, `tw-${name}`, {
      ownerId: owner,
      title: `tw ${name}`,
      tags: ["one", "two"],
      description: "what it is",
      latestVersion: 2,
      fileCount: 1,
      totalBytes: 100,
      likeCount: 1,
      ...more,
    });
  await insert(db, "tf2_hud", [
    src("mine", ids.member, { visibility: "PRIVATE" }),
    src("public", ids.other, { forkCount: 3 }),
    src("unlisted", ids.other, { visibility: "UNLISTED" }),
    src("private", ids.other, { visibility: "PRIVATE" }),
    src("removed", ids.member, { visibility: "PRIVATE", moderatedAt: day(3) }),
    src("removed-other", ids.other, {
      visibility: "PRIVATE",
      moderatedAt: day(3),
    }),
    src("source", ids.other, { forkCount: 0 }),
    src("fork", ids.member, {
      forkOfId: id(world, "tw-source"),
      visibility: "PRIVATE",
    }),
    src("fork2", ids.member, { forkOfId: id(world, "tw-public") }),
    src("empty", ids.member, { latestVersion: 0 }),
    src("long", ids.other, { title: `tw ${"x".repeat(71)}👍👍👍` }),
  ]);
  const names = [
    "mine",
    "public",
    "unlisted",
    "private",
    "removed",
    "removed-other",
    "source",
    "fork",
    "fork2",
    "long",
  ];
  await insert(
    db,
    "tf2_hud_version",
    names.flatMap((name) =>
      [1, 2].map((number) => ({
        id: id(world, `tw-v-${name}-${number}`),
        hudId: id(world, `tw-${name}`),
        number,
        message: number === 1 ? "first" : "",
        autosave: number === 2,
        manifest:
          number === 1
            ? manifest(file("resource/a.res", 0), {
                path: "scripts/gone.txt",
                deleted: true,
              })
            : manifest(file("resource/b.res", 0)),
        fileCount: 1,
        totalBytes: 100,
        createdAt: number === 2 && name !== "public" ? recent : day(1),
      })),
    ),
  );
  await insert(db, "tf2_hud_like", [
    { userId: ids.member, hudId: id(world, "tw-public") },
    { userId: ids.other, hudId: id(world, "tw-mine") },
  ]);
  await insert(db, "tf2_hud_share", [
    {
      id: id(world, "tw-share"),
      hudId: id(world, "tw-fork2"),
      token: id(world, "tw-token"),
    },
  ]);
  const saved = (
    name: string,
    owner: string,
    more: Record<string, unknown> = {},
  ) =>
    loadout(world, `tw-${name}`, {
      ownerId: owner,
      title: `tw ${name}`,
      likeCount: 1,
      ...more,
    });
  await insert(db, "tf2_loadout", [
    saved("mine", ids.member, { visibility: "PRIVATE" }),
    saved("public", ids.other, { forkCount: 2 }),
    saved("private", ids.other, { visibility: "PRIVATE" }),
    saved("removed", ids.member, {
      visibility: "PRIVATE",
      moderatedAt: day(3),
    }),
    saved("removed-other", ids.other, { moderatedAt: day(3) }),
    saved("source", ids.other, { forkCount: 0 }),
    saved("fork", ids.member, { forkOfId: id(world, "tw-source") }),
    saved("fork2", ids.member, { forkOfId: id(world, "tw-public") }),
  ]);
  await insert(db, "tf2_loadout_like", [
    { userId: ids.member, loadoutId: id(world, "tw-public") },
  ]);
}

const written = (world: World) => [
  {
    text: `select id, "ownerId", regexp_replace(slug, '-[0-9a-f]{6}$', '-x') as slug, title, description, tags,
      visibility, "baseCommit", "forkOfId", "latestVersion", "fileCount", "totalBytes", "likeCount", "forkCount",
      "downloadCount", "moderatedAt", "createdAt", "updatedAt" from tf2_hud where title like 'tw%'
      order by title, "ownerId", "forkOfId", "latestVersion", "moderatedAt"`,
  },
  {
    text: `select h.title, h."ownerId", v.number, v.message, v.autosave, v.manifest, v."fileCount", v."totalBytes",
      v."createdAt" from tf2_hud_version v join tf2_hud h on h.id = v."hudId" where h.title like 'tw%'
      order by h.title, h."ownerId", h."forkOfId", h."latestVersion", h."moderatedAt", v.number`,
  },
  {
    text: `select h.title, l."userId" from tf2_hud_like l join tf2_hud h on h.id = l."hudId" where h.title like 'tw%'
      order by h.title, l."userId", h."forkOfId"`,
  },
  {
    text: `select h.title, length(s.token) as length from tf2_hud_share s join tf2_hud h on h.id = s."hudId"
      where h.title like 'tw%' order by h.title`,
  },
  {
    text: `select "userId", sha1 from tf2_hud_user_blob where "userId" = any($1) order by "userId", sha1`,
    values: [[world.ids.member, world.ids.other, world.ids.admin]],
  },
];

const writtenLoadouts = () => [
  {
    text: `select id, title, visibility, "likeCount", "forkCount", "forkOfId", "updatedAt" from tf2_loadout
      where title like 'tw%' order by title`,
  },
  {
    text: `select l.title, k."userId" from tf2_loadout_like k join tf2_loadout l on l.id = k."loadoutId"
      where l.title like 'tw%' order by l.title, k."userId"`,
  },
];

const huds = "/api/tf2-hud/huds";
const loadouts = "/api/tf2-loadout/loadouts";

/** The address of each of these HUDs or loadouts, by id, and some that are none. */
const each =
  (base: string, after: string, names: string[]) => (world: World) => [
    ...names.map((name) => `${base}/${id(world, name)}${after}`),
    `${base}/nothing${after}`,
  ];

const write = {
  before: reset,
  rows: written,
  unstable: ["slug", "shareToken"],
};

/** What a HUD can be made of, right and wrong. */
function newHuds(world: World) {
  const base = { title: "tw new", baseCommit: "c1", manifest: [] };
  const one = (path: string, n = 0) => ({
    ...base,
    manifest: [{ path, sha1: sha(n) }],
  });
  return [
    base,
    {
      ...base,
      title: "  tw Éco HUD — v2!  ",
      description: "d",
      tags: [" Ab ", "É-1_x y", "ab"],
      visibility: "PUBLIC",
      message: "hello",
      extra: 1,
    },
    {
      ...base,
      manifest: [
        { path: "resource/a.res", sha1: sha(0), size: 3 },
        { path: "Materials/b.VTF", sha1: sha(4) },
        { path: "scripts/c.txt", deleted: true },
        { path: "sound/d.wav", sha1: sha(0) },
      ],
    },
    { ...base, forkOfId: id(world, "tw-public") },
    { ...base, forkOfId: id(world, "tw-private") },
    { ...base, forkOfId: id(world, "tw-unlisted") },
    { ...base, forkOfId: id(world, "tw-mine") },
    { ...base, forkOfId: id(world, "tw-removed") },
    { ...base, forkOfId: "nothing" },
    { ...base, forkOfId: "" },
    one("resource/x.res", 3),
    one("resource/x.res", 9),
    one("resource/x.res", 2),
    one("materials/x.vmt", 1),
    one("materials/x.tga", 2),
    one("../x.res"),
    one("resource//x.res"),
    one("resource\\x.res"),
    one("other/x.res"),
    one("resource/x.exe"),
    one("resource/.res"),
    {
      ...base,
      manifest: [
        { path: "resource/a.res", sha1: sha(0) },
        { path: "Resource/A.res", deleted: true },
      ],
    },
    { ...base, manifest: [{ path: "resource/a.res" }] },
    {
      ...base,
      manifest: [{ path: "resource/a.res", sha1: sha(0), deleted: true }],
    },
    {
      ...base,
      manifest: [{ path: "resource/a.res", deleted: false }],
    },
    {
      ...base,
      manifest: [{ path: "resource/a.res", sha1: sha(0), size: 8388609 }],
    },
    { ...base, title: "" },
    { ...base, title: "   " },
    { ...base, title: "x".repeat(81) },
    { ...base, description: null },
    { ...base, description: "x".repeat(2001) },
    { ...base, tags: ["-a"] },
    { ...base, tags: [""] },
    { ...base, tags: ["a".repeat(25)] },
    { ...base, tags: Array(9).fill("a") },
    { ...base, visibility: "OPEN" },
    { title: "tw new", manifest: [] },
    { title: "tw new", baseCommit: "c" },
    { ...base, baseCommit: "c".repeat(65) },
    { ...base, message: "m".repeat(201) },
    { ...base, manifest: {} },
    [],
    "{",
  ];
}

const changes: unknown[] = [
  {},
  { title: " tw renamed " },
  { title: "tw mine", description: "what it is", tags: ["one", "two"] },
  { title: "tw removed", visibility: "PRIVATE" },
  { description: "tw other", tags: [] },
  { visibility: "PUBLIC" },
  {
    autosave: true,
    manifest: [{ path: "resource/a.res", sha1: sha(0) }],
  },
  { manifest: [], message: "cleared" },
  {
    manifest: [{ path: "resource/a.res", sha1: sha(9) }],
    title: "tw no",
  },
  { autosave: "yes" },
  { title: null },
];

export const tf2: Domain = {
  name: "tf2",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const at = (name: string) => id(world, name);
    await insert(
      db,
      "user",
      [
        { name: "Blocked", key: "blocked" },
        { name: "Muted", key: "muted" },
        { name: "Blocker", key: "blocker" },
        { name: "Gone", key: "gone", bannedUntil: "2099-01-01T00:00:00.000Z" },
        { name: "Was banned", key: "was", bannedUntil: day(1) },
        { name: "Profiled", key: "profiled", image: "/a.png" },
      ].map(({ key, ...row }) => ({
        ...row,
        id: at(key),
        email: `${at(key)}@example.test`,
        handle: at(key).toLowerCase().slice(-24),
        updatedAt: day(1),
      })),
    );
    await insert(db, "user_profile", [
      {
        id: at("profile"),
        userId: at("profiled"),
        displayName: 'Shown "é" 👍',
        customImage: "/mine.png",
        updatedAt: day(1),
      },
    ]);
    await insert(db, "user_block", [
      { id: at("b1"), blockerId: member, blockedId: at("blocked") },
      { id: at("b2"), blockerId: at("blocker"), blockedId: member },
    ]);
    await insert(db, "user_mute", [
      { id: at("m1"), muterId: member, mutedId: at("muted") },
    ]);
    await insert(
      db,
      "tf2_hud_blob",
      SIZES.map((size, n) => ({
        sha1: sha(n),
        size,
        storageKey: `tf2-hud/blobs/${n}`,
      })),
    );

    const owners = [
      member,
      other,
      admin,
      banned,
      at("blocked"),
      at("muted"),
      at("blocker"),
      at("gone"),
      at("was"),
      at("profiled"),
    ];
    // Ties in every order there is, so that the ids decide.
    await insert(
      db,
      "tf2_hud",
      owners.map((ownerId, n) =>
        hud(world, `o${n}`, {
          ownerId,
          tags: n % 2 ? ["even", "é tag"] : ["odd"],
          description: `description ${n} 100% _x`,
          likeCount: n % 3,
          forkCount: n % 2,
          downloadCount: n,
          updatedAt: day(2 + (n % 4)),
        }),
      ),
    );
    await insert(db, "tf2_hud", [
      hud(world, "private", { visibility: "PRIVATE", ownerId: other }),
      hud(world, "unlisted", { visibility: "UNLISTED", ownerId: other }),
      hud(world, "removed", { moderatedAt: day(3), visibility: "PRIVATE" }),
      hud(world, "removed-public", { moderatedAt: day(3), ownerId: other }),
      hud(world, "empty", { latestVersion: 0, ownerId: other, tags: null }),
      hud(world, "of-private", {
        forkOfId: at("private"),
        ownerId: at("profiled"),
      }),
      hud(world, "of-public", {
        forkOfId: at("o1"),
        ownerId: at("profiled"),
        title: "Fork of %100",
      }),
      hud(world, "of-unlisted", {
        forkOfId: at("unlisted"),
        ownerId: at("profiled"),
      }),
    ]);
    const versioned = [
      "o0",
      "o1",
      "private",
      "unlisted",
      "removed",
      "removed-public",
      "of-public",
    ];
    await insert(
      db,
      "tf2_hud_version",
      versioned.flatMap((name) =>
        [1, 2, 3].map((number) => ({
          id: at(`v-${name}-${number}`),
          hudId: at(name),
          number,
          message: number === 2 ? "" : `v${number} "é"`,
          autosave: number === 2,
          manifest: manifest(
            file("resource/a.res", 0),
            { path: "scripts/x.txt", deleted: true },
            ...(number === 3 ? [file("materials/b.vmt", 1)] : []),
          ),
          fileCount: number,
          totalBytes: number * 100,
          createdAt: day(number),
        })),
      ),
    );
    await insert(db, "tf2_hud_like", [
      { userId: member, hudId: at("o1") },
      { userId: member, hudId: at("unlisted") },
      { userId: other, hudId: at("o0") },
    ]);
    await insert(
      db,
      "tf2_hud_share",
      ["private", "removed", "removed-public", "o0"].map((name) => ({
        id: at(`s-${name}`),
        hudId: at(name),
        token: at(`tok-${name}`),
      })),
    );

    await insert(
      db,
      "tf2_loadout",
      owners.map((ownerId, n) =>
        loadout(world, `l${n}`, {
          ownerId,
          tfClass: n % 2 ? "demoman" : "scout",
          description: `description ${n}`,
          slots: n % 2 ? { primary: { item: n, paint: 3 } } : {},
          likeCount: n % 3,
          updatedAt: day(2 + (n % 4)),
        }),
      ),
    );
    await insert(db, "tf2_loadout", [
      loadout(world, "lprivate", { visibility: "PRIVATE", ownerId: other }),
      loadout(world, "lunlisted", { visibility: "UNLISTED", ownerId: other }),
      loadout(world, "lremoved", {
        moderatedAt: day(3),
        visibility: "PRIVATE",
      }),
      loadout(world, "lremoved-public", {
        moderatedAt: day(3),
        ownerId: other,
      }),
      loadout(world, "lof-private", {
        forkOfId: at("lprivate"),
        ownerId: at("profiled"),
      }),
      loadout(world, "lof-public", {
        forkOfId: at("l1"),
        ownerId: at("profiled"),
      }),
    ]);
    await insert(db, "tf2_loadout_like", [
      { userId: member, loadoutId: at("l1") },
      { userId: other, loadoutId: at("l0") },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/tf2-hud/huds",
      paths: (world) =>
        [
          "",
          "sort=new",
          "sort=forks",
          "sort=top&limit=3",
          "sort=new&limit=3&mine=false",
          `sort=top&limit=3&cursor=${id(world, "o1")}`,
          `sort=new&limit=3&cursor=${id(world, "o2")}`,
          `sort=forks&limit=3&cursor=${id(world, "o3")}`,
          // A cursor that is private, and one that is not there.
          `limit=3&cursor=${id(world, "private")}`,
          "limit=3&cursor=nothing",
          "cursor=",
          "mine=true",
          "mine=true&sort=new&limit=4",
          "q=100%25",
          "q=_x",
          "q=%C3%89%20TAG",
          "q=fork+of",
          "q=",
          "q=%20%20",
          "q=nothing-at-all",
          "tag=Even",
          "tag=%C3%A9%20tag&q=description",
          "tag=",
          "limit=48",
          "limit=49",
          "limit=0",
          "limit=",
          "limit=1.5",
          "sort=old",
          "mine=yes",
          `q=${"x".repeat(81)}`,
          `tag=${"x".repeat(25)}`,
          `cursor=${"x".repeat(41)}`,
        ].map((query) => `${huds}?${query}`),
    },
    {
      endpoint: "GET /api/tf2-hud/huds/$id",
      paths: (world) => [
        ...each(huds, "", [
          "o0",
          "o1",
          "private",
          "unlisted",
          "removed",
          "removed-public",
          "empty",
          "of-private",
          "of-public",
          "of-unlisted",
        ])(world),
        `${huds}/${id(world, "o1").toLowerCase()}-slug`,
      ],
    },
    {
      endpoint: "GET /api/tf2-hud/huds/$id/versions",
      paths: (world) => [
        ...each(huds, "/versions", ["o0", "o1", "private", "removed"])(world),
        `${huds}/${id(world, "o0").toLowerCase()}-slug/versions`,
      ],
    },
    {
      endpoint: "GET /api/tf2-hud/share/$token",
      paths: (world) =>
        ["private", "removed", "removed-public", "o0", "nothing"].map(
          (name) => `/api/tf2-hud/share/${id(world, `tok-${name}`)}`,
        ),
    },
    {
      ...write,
      endpoint: "POST /api/tf2-hud/blobs/check",
      paths: ["/api/tf2-hud/blobs/check"],
      bodies: [
        { hashes: [sha(0), sha(3), sha(9), sha(0), sha(9)] },
        { hashes: [] },
        { hashes: ["x"] },
        { hashes: [sha(0).toUpperCase()] },
        { hashes: Array(501).fill(sha(0)) },
        {},
      ],
    },
    {
      ...write,
      endpoint: "POST /api/tf2-hud/huds",
      paths: [huds],
      bodies: (world) => newHuds(world).slice(0, 4),
    },
    // The rest by one member, in parts that each end in time.
    ...[0, 1, 2].map((part) => ({
      ...write,
      endpoint: "POST /api/tf2-hud/huds",
      paths: [huds],
      bodies: (world: World) =>
        newHuds(world)
          .slice(4)
          .filter((_, i) => i % 3 === part),
      readers: ["member" as const],
    })),
    {
      ...write,
      endpoint: "PUT /api/tf2-hud/huds/$id",
      paths: each(huds, "", ["tw-mine", "tw-public"]),
      bodies: [{ title: " tw renamed " }],
    },
    // The rest by the owner of most, a HUD at a time, so that each ends in time.
    ...["tw-mine", "tw-removed", "tw-fork2", "tw-empty"].map((name) => ({
      ...write,
      endpoint: "PUT /api/tf2-hud/huds/$id",
      paths: (world: World) => [`${huds}/${id(world, name)}`],
      bodies: changes,
      readers: ["member" as const],
    })),
    {
      // By its slug, Node's update meets no row.
      ...write,
      endpoint: "PUT /api/tf2-hud/huds/$id",
      paths: (world: World) => [
        `${huds}/${id(world, "tw-mine").toLowerCase()}-slug`,
      ],
      bodies: [{}, { title: "tw slug" }, { manifest: [] }],
      readers: ["member", "other"],
    },
    {
      ...write,
      endpoint: "DELETE /api/tf2-hud/huds/$id",
      paths: (world: World) => [
        ...each(huds, "", ["tw-mine", "tw-fork", "tw-fork2", "tw-removed"])(
          world,
        ),
        `${huds}/${id(world, "tw-fork").toLowerCase()}-slug`,
      ],
    },
    {
      ...write,
      endpoint: "POST /api/tf2-hud/huds/$id/fork",
      paths: each(huds, "/fork", [
        "tw-mine",
        "tw-public",
        "tw-unlisted",
        "tw-private",
        "tw-removed",
        "tw-removed-other",
        "tw-empty",
        "tw-long",
      ]),
    },
    {
      ...write,
      endpoint: "POST /api/tf2-hud/huds/$id/like",
      paths: each(huds, "/like", [
        "tw-mine",
        "tw-public",
        "tw-unlisted",
        "tw-private",
        "tw-removed",
      ]),
    },
    {
      ...write,
      endpoint: "POST /api/tf2-hud/huds/$id/download",
      paths: each(huds, "/download", [
        "tw-mine",
        "tw-public",
        "tw-unlisted",
        "tw-private",
        "tw-removed",
        "tw-removed-other",
      ]),
    },
    {
      ...write,
      endpoint: "POST /api/tf2-hud/huds/$id/share",
      paths: (world: World) => [
        ...each(huds, "/share", ["tw-mine", "tw-fork2", "tw-public"])(world),
        `${huds}/${id(world, "tw-mine").toLowerCase()}-slug/share`,
      ],
      unstable: ["token"],
    },
    {
      ...write,
      endpoint: "DELETE /api/tf2-hud/huds/$id/share",
      paths: (world: World) => [
        ...each(huds, "/share", ["tw-mine", "tw-fork2", "tw-public"])(world),
        `${huds}/${id(world, "tw-fork2").toLowerCase()}-slug/share`,
      ],
    },
    {
      ...write,
      endpoint: "POST /api/tf2-hud/huds/$id/versions/$n",
      paths: (world: World) =>
        [
          "tw-mine/versions/1",
          "tw-mine/versions/2",
          "tw-mine/versions/1abc",
          "tw-mine/versions/0",
          "tw-mine/versions/x",
          "tw-mine/versions/-1",
          "tw-mine/versions/9",
          "tw-mine/versions/99999999999",
          "tw-public/versions/1",
          "tw-removed/versions/1",
        ].map((rest) => `${huds}/${id(world, rest)}`),
    },
    {
      endpoint: "GET /api/tf2-loadout/loadouts",
      paths: (world) =>
        [
          "",
          "sort=new",
          "sort=top&limit=3",
          "tfClass=demoman",
          "tfClass=scout&sort=new&limit=2",
          `sort=top&limit=3&cursor=${id(world, "l1")}`,
          `sort=new&limit=3&cursor=${id(world, "l2")}`,
          "limit=3&cursor=nothing",
          "cursor=",
          "mine=true",
          "mine=true&sort=new&tfClass=scout",
          "q=",
          "q=%20",
          "tfClass=demo",
          "sort=forks",
          "limit=49",
          "mine=1",
          `cursor=${"x".repeat(41)}`,
        ].map((query) => `${loadouts}?${query}`),
    },
    {
      endpoint: "GET /api/tf2-loadout/loadouts/$id",
      paths: (world) => [
        ...each(loadouts, "", [
          "l0",
          "l1",
          "lprivate",
          "lunlisted",
          "lremoved",
          "lremoved-public",
          "lof-private",
          "lof-public",
        ])(world),
        `${loadouts}/${id(world, "l1").toLowerCase()}-lslug`,
      ],
    },
    {
      endpoint: "DELETE /api/tf2-loadout/loadouts/$id",
      before: reset,
      rows: writtenLoadouts,
      paths: (world) => [
        ...each(loadouts, "", [
          "tw-mine",
          "tw-fork",
          "tw-fork2",
          "tw-removed",
          "tw-private",
        ])(world),
        `${loadouts}/${id(world, "tw-fork2").toLowerCase()}-lslug`,
      ],
    },
    {
      endpoint: "POST /api/tf2-loadout/loadouts/$id/like",
      before: reset,
      rows: writtenLoadouts,
      paths: each(loadouts, "/like", [
        "tw-mine",
        "tw-public",
        "tw-private",
        "tw-removed",
        "tw-removed-other",
        "tw-source",
      ]),
    },
  ],
};
