import { createHash, scryptSync } from "node:crypto";
import Redis from "ioredis";
import type { Case, Domain, World } from "./cases";
import { insertAll as insert } from "./batch";
import { people } from "./rows";

const GAME = "industrial-messiah";
const PASSWORD = "öpen sesame";
const salt = Buffer.alloc(16, 7);
const HASH = `${salt.toString("base64url")}.${scryptSync(PASSWORD.normalize("NFKC"), salt, 32, { N: 16384, r: 8, p: 1 }).toString("base64url")}`;

const HOUR = 3_600_000;
const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL, { lazyConnect: true }) : null;

/** The moment all the worlds are dated from. */
const base = (world: World) => Number(world.seeded.worldsBase);
const at = (world: World, ms: number) => new Date(base(world) + ms).toISOString();

const id = (world: World, name: string) => `${world.ids.member.slice(0, 40)}-w-${name}`;
const stranger = (world: World) => id(world, "stranger");

/** A code of 8 letters that only this run has. */
function codeOf(world: World, name: string) {
  const letters = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
  const digest = createHash("sha256").update(id(world, name)).digest();
  return [...digest.subarray(0, 8)].map((byte) => letters[byte % 32]).join("");
}

type Owner = "member" | "other" | "admin" | "banned" | "stranger";
const WORLDS: [string, Owner, Record<string, unknown>][] = [
  // Running: somebody hosts it and others are in.
  ["open", "other", { listed: true, host: "other", players: ["other", "admin"], last: -60_000, name: 'Öpen "Fields" 👍' }],
  // The member hosts their own, with a guest.
  ["hosted", "member", { listed: false, host: "member", players: ["member", "other"], last: -30_000, name: "Home" }],
  ["idle", "other", { listed: true, last: -24 * HOUR, name: "Idle 100%_" }],
  ["locked", "other", { listed: true, password: true, last: -2 * HOUR, name: "Locked" }],
  ["full", "other", { listed: true, host: "other", players: ["other"], max: 1, last: -3 * HOUR, name: "Full" }],
  ["newer", "other", { listed: true, last: -4 * HOUR, name: "Newer" }],
  ["shut", "other", { listed: true, last: -5 * HOUR, name: "Shut" }],
  ["secret", "other", { listed: false, last: -6 * HOUR, name: "Secret" }],
  ["known", "other", { listed: false, password: true, last: -7 * HOUR, name: "Known" }],
  // Passed to the member for a moment.
  ["passed", "other", { listed: true, host: "admin", passTo: "member", last: -8 * HOUR, name: "Passed" }],
  ["admins", "admin", { listed: true, last: -9 * HOUR, name: "Admin's" }],
  ["banneds", "banned", { listed: true, last: -10 * HOUR, name: "Banned's" }],
  ["mine", "member", { listed: true, password: true, last: -11 * HOUR, name: "Mine" }],
  ["stale", "other", { listed: true, last: -90 * 24 * HOUR, name: "Stale" }],
];
/** More than a page of public worlds, two of them at one moment. */
const MANY = Array.from({ length: 45 }, (_, n) => n);

const userOf = (world: World, who: Owner) => (who === "stranger" ? stranger(world) : world.ids[who]);

async function reset(world: World) {
  const { db, ids } = world;
  await redis?.connect().catch(() => {});
  // The password's own limits count across both servers, which would let one through and refuse the other.
  for (const key of (await redis?.keys("rl:world-password*")) ?? []) await redis!.del(key);
  const owners = [...Object.values(ids), stranger(world)];
  await db.query(`delete from hosted_world where "ownerId" = any($1)`, [owners]);
  await insert(
    db,
    "hosted_world",
    WORLDS.map(([name, owner, of]) => {
      const host = of.host as Owner | undefined;
      return {
        id: id(world, name),
        game: GAME,
        ownerId: userOf(world, owner),
        name: of.name,
        listed: of.listed,
        code: codeOf(world, name),
        passwordHash: of.password ? HASH : null,
        passwordVersion: of.password ? 1 : 0,
        maxPlayers: of.max ?? 4,
        epoch: 3,
        hostId: host ? userOf(world, host) : null,
        hostKey: host ? "k".repeat(43) : null,
        beatAt: host ? at(world, -1000) : null,
        leaseUntil: host ? at(world, HOUR) : null,
        passTo: of.passTo ? userOf(world, of.passTo as Owner) : null,
        passUntil: of.passTo ? at(world, HOUR) : null,
        playerIds: ((of.players as Owner[] | undefined) ?? []).map((who) => userOf(world, who)),
        version: host ? "1.0" : null,
        build: host ? "build-1" : null,
        format: 1,
        playedSeconds: 120,
        lastPlayedAt: at(world, of.last as number),
        createdAt: at(world, (of.last as number) - 1000),
        updatedAt: at(world, of.last as number),
      };
    }),
  );
  await insert(
    db,
    "hosted_world",
    MANY.map((n) => ({
      id: id(world, `many${String(n).padStart(2, "0")}`),
      game: GAME,
      ownerId: stranger(world),
      name: `Many ${n}`,
      listed: true,
      code: codeOf(world, `many${n}`),
      maxPlayers: 8,
      lastPlayedAt: at(world, -20 * HOUR - Math.floor(n / 2) * 60_000),
      createdAt: at(world, -30 * HOUR),
      updatedAt: at(world, -30 * HOUR),
    })),
  );
  const member = (name: string, who: Owner, seen: number, banned = false, pwv = 0) => ({
    worldId: id(world, name),
    userId: userOf(world, who),
    banned,
    passwordVersion: pwv,
    joinedAt: at(world, -48 * HOUR),
    lastSeenAt: at(world, seen),
  });
  await insert(db, "hosted_world_member", [
    member("open", "member", -HOUR),
    member("open", "admin", -HOUR),
    member("shut", "member", -2 * HOUR, true),
    member("secret", "member", -3 * HOUR),
    member("known", "member", -4 * HOUR, false, 1),
    member("known", "admin", -4 * HOUR, false, 0),
    member("idle", "other", -HOUR),
    member("hosted", "other", -HOUR),
    member("hosted", "admin", -HOUR, true),
    member("hosted", "banned", -HOUR),
    member("mine", "other", -HOUR),
    member("mine", "stranger", -HOUR, true),
    member("many00", "member", -5 * HOUR),
    member("many01", "member", -5 * HOUR, true),
  ]);
  const save = (world_: string, name: string, by: Owner | null, format: number, when: number) => ({
    id: id(world, `save-${name}`),
    worldId: id(world, world_),
    epoch: 2,
    byId: by ? userOf(world, by) : null,
    storageKey: `worlds/${id(world, world_)}/${name}`,
    size: 1234,
    version: "0.9",
    format,
    playedSeconds: 60,
    createdAt: at(world, when),
  });
  await insert(db, "hosted_world_save", [
    save("mine", "a", "member", 1, -3 * HOUR),
    save("mine", "b", null, 1, -2 * HOUR),
    save("mine", "c", "other", 1, -HOUR),
    save("mine", "d", "stranger", 1, -HOUR),
    save("newer", "e", "other", 9, -HOUR),
    save("idle", "f", "other", 1, -HOUR),
  ]);
}

/** Every row a write may touch. What is random is looked at for its form, or against what was there. */
const rows = (world: World) => [
  {
    text: `select case when id like $2 then id end as id, game, "ownerId", name, listed, length(code) as code_length,
        code ~ '^[A-HJ-NP-Z2-9]{8}$' as code_form, code = any($3) as code_as_before, left("passwordHash", 0) as has_hash,
        length("passwordHash") as hash_length, "passwordHash" = $4 as hash_as_before, "passwordVersion", "maxPlayers", epoch,
        "hostId", length("hostKey") as key_length, "beatAt", "leaseUntil", "passTo", "passUntil", "playerIds", version,
        build, format, "playedSeconds", "lastPlayedAt", "createdAt", "updatedAt"
      from hosted_world where "ownerId" = any($1) order by name, "ownerId"`,
    values: [
      [...Object.values(world.ids), stranger(world)],
      `${id(world, "")}%`,
      WORLDS.map(([name]) => codeOf(world, name)),
      HASH,
    ],
  },
  {
    text: `select * from hosted_world_member where "userId" = any($1) order by "worldId", "userId"`,
    values: [[...Object.values(world.ids), stranger(world)]],
  },
];

/** A game's tokens: a good one, one of another scope, one over, one revoked, and a banned member's. */
const TOKENS = ["good", "scope", "over", "revoked", "banned", "unknown"] as const;
const token = (world: World, name: string) => `world-token-${name}-${world.ids.member}`;
const bearer =
  (...names: (typeof TOKENS)[number][]) =>
  (world: World) =>
    names.map((name) => ({ authorization: `Bearer ${token(world, name)}` }));

const one = (more: Omit<Case, "before" | "rows">): Case => ({ before: reset, rows, ...more });
const read = (more: Case): Case => more;
/** A write: every reader and token with the first of `bodies`, and every body by the two it is meant for. */
function write(more: Omit<Case, "before" | "rows">): Case[] {
  const { bodies, headers, ...rest } = more;
  if (!bodies) return [one(more)];
  const first = (world: World) => (typeof bodies === "function" ? bodies(world) : bodies).slice(0, 1);
  return [
    one({ ...rest, headers, bodies: first }),
    one({ ...rest, bodies, readers: ["member", "other"] }),
  ];
}
const world_ = (name: string) => (world: World) => `/api/worlds/${id(world, name)}`;
const paths =
  (suffix: string, ...names: string[]) =>
  (world: World) =>
    [...names.map((name) => `${world_(name)(world)}${suffix}`), `/api/worlds/nothing${suffix}`];

export const worlds: Domain = {
  name: "worlds",
  async seed(world) {
    const { db, ids } = world;
    const worldsBase = String(Date.now() - 60_000);
    world.seeded.worldsBase = worldsBase;
    const past = stranger(world);
    await people(db, [{ id: past, name: "", email: `${past}@example.test` }]);
    await db.query(
      `insert into user_profile (id, "userId", "displayName", "updatedAt") values ($1, $2, $3, now()) on conflict do nothing`,
      [`${past}-p`, ids.other, 'Otto "the" 👷 Otherson, past forty letters'],
    );
    await insert(db, "oauth_client", [{ id: id(world, "client"), clientId: id(world, "client"), redirectUris: ["x://y"] }]);
    const later = new Date(Date.now() + 24 * HOUR).toISOString();
    const row = (name: string, userId: string, more: Record<string, unknown> = {}) => ({
      id: id(world, `token-${name}`),
      token: createHash("sha256").update(token(world, name)).digest("base64url"),
      clientId: id(world, "client"),
      userId,
      scopes: ["openid", "worlds"],
      expiresAt: later,
      createdAt: new Date().toISOString(),
      ...more,
    });
    await insert(db, "oauth_access_token", [
      row("good", ids.member),
      row("scope", ids.member, { scopes: ["openid"] }),
      row("over", ids.member, { expiresAt: "2026-01-01" }),
      row("revoked", ids.member, { revoked: "2026-01-01" }),
      row("banned", ids.banned),
    ]);
    await reset(world);
    return { worldsBase };
  },
  cases: [
    read({
      endpoint: "GET /api/worlds/me",
      paths: ["/api/worlds/me"],
      headers: bearer(...TOKENS),
    }),
    read({
      endpoint: "GET /api/worlds",
      paths: (world) => {
        const list = `/api/worlds?game=${GAME}`;
        const cursor = (ms: number, name: string) => `${list}&cursor=${base(world) + ms}_${id(world, name)}`;
        return [
          list,
          `${list}&q=many`,
          `${list}&q=%20%C3%96pen%20`,
          `${list}&q=%25`,
          `${list}&q=_`,
          `${list}&q=nothing-like-it`,
          `${list}&q=%22`,
          `${list}&q=${"x".repeat(41)}`,
          `${list}&q=`,
          cursor(-20 * HOUR - 10 * 60_000, "many21"),
          cursor(-20 * HOUR - 10 * 60_000, "many00"),
          cursor(-2 * HOUR, "locked"),
          `${list}&cursor=abc_def`,
          `${list}&cursor=_x`,
          `${list}&cursor=123_`,
          `${list}&cursor=0_x`,
          `${list}&cursor=1.5e12_x_y`,
          `${list}&cursor=${"9".repeat(101)}`,
          `${list}&game=nothing`,
          "/api/worlds?game=other",
          "/api/worlds",
        ];
      },
      nodes: () => [`/api/worlds?game=${GAME}&cursor=-5_x`, `/api/worlds?game=${GAME}&cursor=1e20_x`],
      headers: bearer("good", "scope"),
    }),
    read({
      endpoint: "GET /api/worlds/mine",
      paths: [`/api/worlds/mine?game=${GAME}`, "/api/worlds/mine?game=other", "/api/worlds/mine"],
      headers: bearer("good", "banned", "over"),
    }),
    read({
      endpoint: "GET /api/worlds/code/$code",
      paths: (world) => {
        const of = (name: string) => `/api/worlds/code/${codeOf(world, name)}`;
        const code = codeOf(world, "open");
        return [
          of("open"),
          `/api/worlds/code/${code.slice(0, 4).toLowerCase()}-${code.slice(4)}`,
          of("secret"),
          of("shut"),
          of("mine"),
          of("locked"),
          of("banneds"),
          "/api/worlds/code/AAAAAAAA",
          "/api/worlds/code/short",
          "/api/worlds/code/OOOOOOOO",
        ];
      },
      headers: bearer("good", "scope"),
    }),
    read({
      endpoint: "GET /api/worlds/$id/saves",
      paths: paths("/saves", "mine", "open", "admins", "banneds"),
      headers: bearer("good"),
    }),
    ...write({
      endpoint: "POST /api/worlds",
      paths: ["/api/worlds"],
      // The member has two worlds here, so a third is made; the other has many.
      // The first is refused before the cap of worlds is looked at, whose answer reads as a used-up limit does.
      bodies: [
        {},
        { game: GAME, name: "  New\n\u200b  world ", visibility: "public", maxPlayers: 4 },
        { game: GAME, name: "e\u0301 👍", visibility: "unlisted", password: "a b", maxPlayers: 32 },
        { game: GAME, name: "x".repeat(40), visibility: "unlisted", maxPlayers: 1 },
        { game: GAME, name: "x".repeat(41), visibility: "unlisted", maxPlayers: 1 },
        { game: GAME, name: " \u200b ", visibility: "unlisted", maxPlayers: 1 },
        { game: GAME, name: `a${" ".repeat(200)}`, visibility: "unlisted", maxPlayers: 1 },
        { game: GAME, name: "n", visibility: "hidden", maxPlayers: 4 },
        { game: GAME, name: "n", visibility: "public", maxPlayers: 33 },
        { game: GAME, name: "n", visibility: "public", maxPlayers: 4.5 },
        { game: GAME, name: "n", visibility: "public", maxPlayers: 4, password: "" },
        { game: GAME, name: "n", visibility: "public", maxPlayers: 4, password: null },
        { game: GAME, name: "n", visibility: "public", maxPlayers: 4, password: "p".repeat(65) },
        { game: "chess", name: "n", visibility: "public", maxPlayers: 4 },
        { name: "n" },
      ],
      unstable: ["code"],
    }),
    ...write({
      endpoint: "PATCH /api/worlds/$id",
      paths: paths("", "mine", "open", "banneds"),
      bodies: [
        { name: " Re\tnamed " },
        {},
        { visibility: "unlisted" },
        { password: null },
        { password: "new one" },
        { newCode: true },
        { newCode: false, name: "All", visibility: "public" },
        { name: "" },
        { password: "" },
        { newCode: "yes" },
        null,
      ],
      // A new code is random.
      unstable: ["code"],
      headers: bearer("good", "banned"),
    }),
    ...write({
      endpoint: "POST /api/worlds/$id/ban",
      paths: paths("/ban", "hosted", "mine", "open"),
      bodies: (world) => [
        { userId: world.ids.other, banned: true },
        { userId: world.ids.other, banned: false },
        { userId: world.ids.admin, banned: false },
        { userId: world.ids.member, banned: true },
        { userId: stranger(world), banned: true },
        { userId: "nobody", banned: true },
        { userId: "nobody", banned: false },
        { userId: "", banned: true },
        { userId: world.ids.other },
        { userId: world.ids.other, banned: "true" },
      ],
    }),
    ...write({
      endpoint: "POST /api/worlds/$id/beat",
      paths: paths("/beat", "hosted", "open"),
      bodies: (world) => [
        {
          epoch: 3,
          players: [world.ids.other, world.ids.admin, world.ids.member, "nobody", world.ids.banned, world.ids.other],
          seconds: 99.9,
        },
        { epoch: 3, players: [], seconds: 0 },
        { epoch: 2, players: [], seconds: 1 },
        { epoch: 0, players: [], seconds: 1 },
        { epoch: 3, players: [""], seconds: 1 },
        { epoch: 3, players: Array(65).fill("x"), seconds: 1 },
        { epoch: 3, players: [], seconds: -1 },
        { epoch: 3, players: [], seconds: 2_000_000_001 },
        { epoch: 3, seconds: 1 },
        '{"epoch":3,"players":[],"seconds":1e999}',
      ],
      anyOrder: ["banned"],
      headers: bearer("good", "banned"),
    }),
    one({
      endpoint: "POST /api/worlds/$id/leave",
      paths: paths("/leave", "open", "shut", "secret"),
      headers: bearer("good", "banned"),
    }),
    ...write({
      endpoint: "POST /api/worlds/$id/pass",
      paths: paths("/pass", "hosted", "open"),
      bodies: (world) => [
        { epoch: 3, to: world.ids.other },
        { epoch: 3, to: world.ids.admin },
        { epoch: 3, to: world.ids.member },
        { epoch: 2, to: world.ids.other },
        { epoch: 3, to: "nobody" },
        { epoch: 3 },
      ],
    }),
    ...write({
      endpoint: "POST /api/worlds/$id/rest",
      paths: paths("/rest", "hosted", "open"),
      bodies: [{ epoch: 3 }, { epoch: 2 }, { epoch: 1.5 }, {}],
      headers: bearer("good"),
    }),
    ...write({
      endpoint: "POST /api/worlds/enter",
      paths: ["/api/worlds/enter"],
      bodies: (world) => [
        { code: codeOf(world, "secret") },
        { code: codeOf(world, "locked") },
        { code: codeOf(world, "locked"), password: PASSWORD },
        { code: codeOf(world, "locked"), password: PASSWORD.normalize("NFD") },
        { code: codeOf(world, "locked"), password: "wrong" },
        { code: codeOf(world, "locked"), password: "" },
        { code: codeOf(world, "known") },
        { code: codeOf(world, "shut") },
        { code: codeOf(world, "mine") },
        { code: `https://rmhstudios.com/worlds/${codeOf(world, "open")}?x` },
        { code: "AAAAAAAA" },
        { code: "" },
        { code: "x".repeat(41) },
        {},
      ],
    }),
    ...write({
      endpoint: "POST /api/worlds/join",
      paths: ["/api/worlds/join"],
      bodies: (world) => {
        const ask = { game: GAME, version: "1.0", build: "build-1", format: 1 };
        const of = (name: string, more: object = {}) => ({ ...ask, id: id(world, name), ...more });
        return [
          of("idle"),
          of("open"),
          of("open", { build: "build-2" }),
          of("open", { lost: 3 }),
          of("open", { lost: 2 }),
          of("hosted"),
          of("full"),
          of("newer"),
          of("newer", { format: 9 }),
          of("passed"),
          of("shut"),
          of("secret"),
          of("locked", { password: PASSWORD }),
          of("locked"),
          of("stale"),
          { ...ask, code: codeOf(world, "secret") },
          { ...ask, id: id(world, "idle"), code: "" },
          { ...ask, id: id(world, "idle"), code: codeOf(world, "idle") },
          ask,
          { ...ask, id: "nothing" },
          of("idle", { format: -1 }),
          of("idle", { version: "" }),
          of("idle", { lost: -1 }),
        ];
      },
      // A host's key is random, and a note says until when it holds.
      unstable: ["hostKey", "ticket", "token"],
      headers: bearer("good", "banned"),
    }),
  ],
};
