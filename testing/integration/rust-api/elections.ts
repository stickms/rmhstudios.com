import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/** A code of this run, one for each `n`. */
const code = (member: string, n: number) => {
  let sum = 7;
  for (const c of member) sum = (sum * 31 + c.charCodeAt(0)) % 1_000_003;
  let left = sum * 100 + n;
  let out = "";
  for (let i = 0; i < 8; i++, left = Math.floor(left / 32))
    out = ALPHABET[left % 32] + out;
  return out;
};
const of = (ids: World["ids"], name: string) => `${ids.member}-el-${name}`;

/* ── Leagues ── */

/** name, code number, owner, members beyond the owner. */
const leagues = (ids: World["ids"]) =>
  [
    ["theirs", 1, ids.other, [ids.admin]],
    ["mine", 2, ids.member, [ids.other]],
    ["full", 3, ids.other, []],
  ] as const;

async function restoreLeagues({ db, ids }: World) {
  const readers = Object.values(ids);
  await db.query(
    `delete from election_league where "ownerId" = any($1) and id not like $2`,
    [readers, `${of(ids, "l")}%`],
  );
  for (const [name, n, owner, members] of leagues(ids)) {
    await insert(db, "election_league", [
      {
        id: of(ids, `l-${name}`),
        code: code(ids.member, n),
        name: `The "${name}" league 🗳️`,
        cycle: "2028",
        ownerId: owner,
        createdAt: "2026-02-01T00:00:00.000Z",
      },
    ]);
    await db.query(
      `delete from election_league_member where "leagueId" = $1 and "userId" = any($2) and "userId" <> all($3)`,
      [of(ids, `l-${name}`), readers, [owner, ...members]],
    );
    await insert(
      db,
      "election_league_member",
      [owner, ...members].map((userId) => ({
        id: of(ids, `lm-${name}-${userId}`),
        leagueId: of(ids, `l-${name}`),
        userId,
        picks: {},
        joinedAt: "2026-02-01T00:00:00.000Z",
      })),
    );
  }
  // `admin` owns as many as one may.
  await insert(
    db,
    "election_league",
    Array.from({ length: 10 }, (_, n) => ({
      id: of(ids, `l-many${n}`),
      code: code(ids.member, 40 + n),
      name: `Many ${n}`,
      cycle: "2026-03-03",
      ownerId: ids.admin,
      createdAt: "2026-01-01T00:00:00.000Z",
    })),
  );
  await insert(
    db,
    "election_league_member",
    Array.from({ length: 10 }, (_, n) => ({
      id: of(ids, `lm-many${n}`),
      leagueId: of(ids, `l-many${n}`),
      userId: ids.admin,
      joinedAt: "2026-01-01T00:00:00.000Z",
    })),
  );
}

const leagueRows = ({ ids }: World) => [
  {
    text: `select name, cycle, "ownerId", length(code) as length, code ~ '^[A-HJ-NP-Z2-9]{8}$' as shaped, "createdAt"
      from election_league where "ownerId" = any($1) order by "ownerId", name, cycle`,
    values: [Object.values(ids)],
  },
  {
    text: `select l.name, m."userId", m.picks, m."pickedAt", m."joinedAt" from election_league_member m
      join election_league l on l.id = m."leagueId" where l."ownerId" = any($1) order by l.name, m."userId"`,
    values: [Object.values(ids)],
  },
];

const leaguePaths = ({ ids }: World) =>
  [
    code(ids.member, 1),
    code(ids.member, 2),
    code(ids.member, 3),
    code(ids.member, 1).toLowerCase(),
    code(ids.member, 99),
    "ABC",
    "ABCDEFGH1",
    "OOOOOOOO",
    "x%20y",
  ].map((c) => `/api/elections/leagues/${c}`);

/* ── Rooms ── */

const YT = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
const stream = (url: unknown, id = "a") => ({ id, kind: "stream", url });
const one = (pane: unknown) => ({ layout: "1", panes: [pane] });

/** Stored as they are: what a read makes of each. */
const STORED: unknown[] = [
  {
    layout: "3l",
    panes: [
      stream(YT, "p1"),
      { id: "p2", kind: "race", follow: "major", state: null, office: "senate" },
      { id: "p3", kind: "chat" },
    ],
  },
  {
    layout: "4",
    panes: [
      { kind: "race", id: "d", state: "XX" },
      { kind: "graph", id: "d", extra: 1 },
      stream("https://vimeo.com/1", "d"),
      { kind: "nothing", id: "q" },
      { kind: "chat", id: "past-the-four" },
    ],
  },
  { layout: "2h", panes: [{ kind: "map", id: "p1" }] },
  { layout: "2v", panes: [{ kind: "wire", id: "w", state: "TX" }] },
  { layout: "9", panes: "no" },
  { layout: "4", panes: [] },
  { panes: [{ kind: "events", id: "é👍", office: "house" }] },
  [],
  [1, 2],
  "a text",
  7,
  { layout: "1", panes: [stream(undefined), stream("x".repeat(301), "b")] },
  { layout: "4", panes: [{ kind: "chat", id: "x2" }] },
  {
    layout: "4",
    panes: [
      { kind: "race", id: "1", follow: "no" },
      { kind: "race", id: "2", office: null },
      { kind: "wire", id: "3", state: null },
      { kind: "chat", id: "" },
    ],
  },
];

async function restoreRooms({ db, ids }: World) {
  await db.query(
    `delete from election_room where "ownerId" = any($1) and id not like $2`,
    [Object.values(ids), `${of(ids, "r")}%`],
  );
  const room = (n: number, rest: Record<string, unknown> = {}) => ({
    id: of(ids, `r-${String(n).padStart(3, "0")}`),
    code: code(ids.member, 100 + n),
    name: `Room "${n}" <b> 🗳️`,
    visibility: "PUBLIC",
    // Banned members create none, so this many takes nobody's allowance.
    ownerId: ids.banned,
    electionDate: "2028-11-07",
    config: STORED[n % STORED.length],
    createdAt: new Date(Date.UTC(2026, 0, 1, 0, Math.floor(n / 3))).toISOString(),
    updatedAt: "2026-01-01T00:00:00.000Z",
    expiresAt: "2030-01-01T00:00:00.000Z",
    ...rest,
  });
  await insert(db, "election_room", [
    ...Array.from({ length: 34 }, (_, n) => room(n)),
    room(40, { visibility: "PRIVATE" }),
    room(41, { ownerId: ids.member, electionDate: "2030-11-05" }),
    room(42, {
      ownerId: ids.member,
      electionDate: "2030-11-05",
      config: { panes: [{ kind: "chat" }, { kind: "chat" }, {}, 3, { kind: "x" }] },
    }),
    room(43, { ownerId: ids.member, expiresAt: "2026-01-01T00:00:00.000Z" }),
    // `admin` has as many as one may.
    ...Array.from({ length: 10 }, (_, n) =>
      room(50 + n, { ownerId: ids.admin, electionDate: "2032-11-02" }),
    ),
  ]);
}

const roomRows = ({ ids }: World) => [
  {
    text: `select name, visibility::text, "ownerId", "electionDate", config, "createdAt", "updatedAt", "expiresAt",
        length(code) as length, code ~ '^[A-HJ-NP-Z2-9]{8}$' as shaped
      from election_room where "ownerId" = any($1) order by "ownerId", name, "createdAt", id like $2 desc, "electionDate"`,
    values: [Object.values(ids), `${of(ids, "r")}%`],
  },
];

const roomPaths = ({ ids }: World) =>
  [
    ...STORED.map((_, n) => code(ids.member, 100 + n)),
    code(ids.member, 140),
    code(ids.member, 141).toLowerCase(),
    code(ids.member, 142),
    code(ids.member, 143),
    code(ids.member, 99),
    "ABC",
    "OOOOOOOO",
  ].map((c) => `/api/elections/rooms/${c}`);

const LINKS = [
  "",
  YT,
  "  https://youtu.be/dQw4w9WgXcQ  ",
  "HTTPS://WWW.YOUTUBE.COM/embed/dQw4w9WgXcQ",
  "https://m.youtube.com/live/dQw4w9WgXcQ/x#t=%",
  "https://youtube.com/shorts/dQw4w9WgXcQ?t=1m#t=%",
  "https://youtube.com/shorts/dQw4w9WgXcQ#t=%",
  "https://youtube.com/shorts/short",
  "https://youtube.com/watch?v=dQw4w9WgXcQx",
  "https://youtube.com/playlist?list=abc",
  "https://youtube.com/@somebody",
  "https://youtube.com:443/v/dQw4w9WgXcQ",
  "https://youtube.com./watch?v=dQw4w9WgXcQ",
  "https://you%74ube.com/watch/dQw4w9WgXcQ",
  "http://youtube-nocookie.com/embed/dQw4w9WgXcQ",
  "ftp://youtube.com/watch?v=dQw4w9WgXcQ",
  "youtube.com/watch?v=dQw4w9WgXcQ",
  "https://twitch.tv/some_body",
  "https://go.twitch.tv/some_body/",
  "https://twitch.tv/ab",
  "https://twitch.tv/some/body",
  "https://twitch.tv/videos",
  "https://twitch.tv/videos/12",
  "https://twitch.tv/videos/123456",
  "https://twitch.tv/videos/1234567890123",
  "https://twitch.tv/videos/abc",
  "https://player.twitch.tv/?channel=somebody",
  "https://player.twitch.tv/?video=v123456&t=1h",
  "https://player.twitch.tv/?video=x",
  "https://player.twitch.tv/somebody",
  "https://vimeo.com/12345",
  "https://example.com/a.mp4",
  "https://example.com/%ff.mp4",
  "javascript:alert(1)",
  `https://youtube.com/watch?v=dQw4w9WgXcQ&x=${"y".repeat(300)}`,
];

const newRoom = (rest: Record<string, unknown> = {}) => ({
  name: "  My <room> 👍  ",
  visibility: "PRIVATE",
  cycle: "2028",
  ...rest,
});

const roomBodies = [
  newRoom(),
  newRoom({ visibility: "PUBLIC", cycle: "2028-11-07", junk: 1 }),
  newRoom({ cycle: "2028-03-05" }),
  newRoom({ cycle: "2028-11-05" }),
  newRoom({ cycle: "2026" }),
  newRoom({ cycle: "2027" }),
  newRoom({ cycle: "2028-02-30" }),
  newRoom({ cycle: "" }),
  newRoom({ cycle: "20280000000" }),
  newRoom({ name: " a " }),
  newRoom({ name: "👍" }),
  newRoom({ name: "👍".repeat(60) }),
  newRoom({ config: one({ kind: "chat", id: "👍".repeat(24) }) }),
  newRoom({ config: one(stream(`https://youtu.be/dQw4w9WgXcQ?${"👍".repeat(200)}`)) }),
  newRoom({ name: "a".repeat(61) }),
  newRoom({ visibility: "public" }),
  newRoom({ config: null }),
  newRoom({ config: "x" }),
  newRoom({ config: [] }),
  newRoom({ config: { layout: "1" } }),
  newRoom({ config: { layout: "1", panes: [] } }),
  newRoom({ config: { layout: "1", panes: [1, 2, 3, 4, 5] } }),
  newRoom({ config: one({ kind: "race", id: "a", state: "XX" }) }),
  newRoom({ config: one({ kind: "race", id: "a", extra: true }) }),
  newRoom({ config: { layout: "4", panes: STORED.slice(0, 1) } }),
  ...[STORED[0], STORED[2], STORED[3], STORED[12]].map((config) =>
    newRoom({ config }),
  ),
  ...LINKS.map((url) => newRoom({ config: one(stream(url)) })),
  "{",
  {},
];

const electionCases: Case[] = [
  { endpoint: "GET /api/elections/markets", paths: ["/api/elections/markets"] },
  {
    endpoint: "GET /api/elections/leagues",
    paths: ["/api/elections/leagues", "/api/elections/leagues?x=1"],
    before: restoreLeagues,
  },
  {
    endpoint: "POST /api/elections/leagues",
    paths: ["/api/elections/leagues"],
    bodies: [
      { name: "  A \u0001 new\n\n league ", cycle: "2028" },
      { name: "By date", cycle: "2028-11-07" },
      { name: "A special one", cycle: "2027-03-02" },
      { name: "Old", cycle: "2026" },
      { name: "Unknown", cycle: "2027" },
      { name: "Unknown", cycle: "20" },
      { name: "a", cycle: "2028" },
      { name: " \u0001a ", cycle: "2028" },
      { name: "👍", cycle: "2028" },
      { name: "👍👍", cycle: "2028" },
      { name: "👍".repeat(60), cycle: "2028" },
      { name: "👍".repeat(61), cycle: "2028" },
      { name: "a".repeat(61), cycle: "2028" },
      { name: 5, cycle: "2028" },
      { name: "No cycle" },
      "{",
    ],
    before: restoreLeagues,
    rows: leagueRows,
    unstable: ["code"],
  },
  {
    endpoint: "POST /api/elections/leagues/$code",
    paths: leaguePaths,
    before: restoreLeagues,
    rows: leagueRows,
  },
  {
    // A league that is full: `member` is refused, its owner is told it is in.
    endpoint: "POST /api/elections/leagues/$code",
    paths: ({ ids }) => [`/api/elections/leagues/${code(ids.member, 3)}`],
    readers: ["member", "other", "admin"],
    before: async (world) => {
      await restoreLeagues(world);
      const { db, ids } = world;
      const extra = Array.from({ length: 49 }, (_, n) => `${ids.member}-v${n}`);
      await people(
        db,
        extra.map((id) => ({ id, email: `${id}@example.test`, createdAt: ago(1) })),
      );
      await insert(
        db,
        "election_league_member",
        extra.map((userId, n) => ({
          id: of(ids, `lm-v${n}`),
          leagueId: of(ids, "l-full"),
          userId,
          joinedAt: "2026-02-02T00:00:00.000Z",
        })),
      );
    },
    rows: leagueRows,
  },
  {
    endpoint: "DELETE /api/elections/leagues/$code",
    paths: leaguePaths,
    before: restoreLeagues,
    rows: leagueRows,
  },
  {
    endpoint: "GET /api/elections/rooms",
    paths: [
      "/api/elections/rooms?cycle=2028",
      "/api/elections/rooms?cycle=2028-11-07&x=1",
      "/api/elections/rooms?cycle=2030",
      "/api/elections/rooms?cycle=2032-11-02",
      "/api/elections/rooms?cycle=2029-01-02",
      "/api/elections/rooms?cycle=2027",
      "/api/elections/rooms?cycle=",
      "/api/elections/rooms?cycle=20280000000",
      "/api/elections/rooms?cycle=x&cycle=2028",
      "/api/elections/rooms",
    ],
    before: restoreRooms,
    // The read sweeps the expired rooms away, which Node does not wait for.
    rows: ({ ids }) => [
      { text: `select rust_expired_rooms($1)`, values: [`${of(ids, "r")}%`] },
    ],
  },
  {
    endpoint: "POST /api/elections/rooms",
    paths: ["/api/elections/rooms"],
    bodies: roomBodies,
    readers: ["nobody", "member", "admin", "banned"],
    before: restoreRooms,
    rows: roomRows,
    unstable: ["code"],
  },
  {
    endpoint: "GET /api/elections/rooms/$code",
    paths: roomPaths,
    before: restoreRooms,
  },
  {
    endpoint: "DELETE /api/elections/rooms/$code",
    paths: ({ ids }) =>
      [100, 140, 141, 143, 99]
        .map((n) => `/api/elections/rooms/${code(ids.member, n)}`)
        .concat("/api/elections/rooms/ABC"),
    before: restoreRooms,
    rows: roomRows,
  },
];

export const elections: Domain = {
  name: "elections",
  async seed(world) {
    const { db, ids } = world;
    await insert(
      db,
      "prediction",
      Array.from({ length: 32 }, (_, n) => ({
        id: of(ids, `m${String(n).padStart(2, "0")}`),
        title: `Election "${n}"?`,
        description: n % 3 ? "Who <wins> 🗳️" : null,
        creatorId: n % 2 ? ids.other : null,
        status: ["OPEN", "OPEN", "RESOLVED_YES", "RESOLVED_NO", "PENDING", "OPEN", "DENIED"][n % 7],
        resolverKey: ["election.chamber", "election.race", "something.else"][n % 8 === 3 ? 2 : n % 2],
        isAiGenerated: n % 5 === 0,
        subjectUrl: n % 2 ? "/elections" : null,
        qYes: n * 37.25,
        qNo: n === 7 ? 5000 : (31 - n) * 11.1,
        b: n % 2 ? 120 : 75.5,
        volume: n * 10,
        closesAt: n % 2 ? "2028-11-07T12:00:00.123Z" : null,
        resolvedAt: n % 7 === 2 ? "2026-11-04T00:00:00.000Z" : null,
        // Two at one moment.
        createdAt: new Date(Date.UTC(2031, 0, 1, 0, Math.floor(n / 2))).toISOString(),
        updatedAt: "2026-01-01",
      })),
    );
    // Its own statement inside, so that it looks after it has waited.
    await db.query(
      `create or replace function rust_expired_rooms(text) returns bigint language plpgsql volatile as $$
       begin perform pg_sleep(0.1);
       return (select count(*) from election_room where id like $1 and "expiresAt" <= now()); end $$`,
    );
    await restoreLeagues(world);
    await restoreRooms(world);
    return {};
  },
  cases: electionCases,
};
