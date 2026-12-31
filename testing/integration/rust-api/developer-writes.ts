/**
 * The developer API's writes to the key owner's own things. Each has one case asked with every key, with a plain body,
 * and one asked by the owner's own key with every body and address that can be wrong.
 */
import { createHash } from "node:crypto";
import Redis from "ioredis";
import type { Case, World } from "./cases";
import { insert } from "./insert";
import { forgetSpent, keyOf, presented } from "./developer-read";

const iso = (day: number) =>
  `2026-12-${String(day).padStart(2, "0")}T12:00:00.000`;
const at = ({ ids }: World, name: string) => `${ids.member}-w-${name}`;
const writer = (world: World) => ({
  authorization: `Bearer ${keyOf(world, "writer")}`,
});

/** A key of the member's with the scopes a wildcard does not give. */
export async function seedWrites(world: World) {
  const { member, other } = world.ids;
  await insert(world.db, "developer_api_key", [
    {
      id: `${member}-key-writer`,
      userId: member,
      name: "writer",
      prefix: "rmh_live_abcde",
      hashedKey: createHash("sha256")
        .update(keyOf(world, "writer"))
        .digest("hex"),
      scopes: ["*", "write:homes", "write:ladder", "write:notifications"],
      testMode: false,
      createdAt: new Date(Date.UTC(2025, 0, 1)),
      allowedCidrs: [],
    },
  ]);
  for (const [n, name] of [
    [1, "friend"],
    [2, "blocked"],
    [3, "left"],
    [4, "leaving"],
    [5, "banned"],
  ] as const) {
    const id = at(world, name);
    await world.db.query(
      `insert into "user" (id, name, email, handle, "updatedAt", "deletionScheduledAt", "bannedUntil")
       values ($1, $2, $3, $4, now(), $5, $6) on conflict do nothing`,
      [
        id,
        `W ${n}`,
        `${id}@example.test`,
        `w_${name}_${member.slice(0, 10).toLowerCase()}`,
        name === "leaving" ? iso(1) : null,
        name === "banned" ? "2030-01-01T00:00:00" : null,
      ],
    );
  }
  await insert(world.db, "user_block", [
    {
      id: at(world, "block"),
      blockerId: at(world, "blocked"),
      blockedId: member,
    },
  ]);
  const listing = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, name),
    listingType: "RENT",
    propertyType: "APARTMENT",
    title: `H ${name}`,
    description: "d",
    priceCents: 100_000,
    beds: 2,
    baths: 1.5,
    city: "c",
    state: "s",
    lat: 1,
    lng: 2,
    authorId: other,
    updatedAt: iso(1),
    ...more,
  });
  await insert(world.db, "home_listing", [
    listing("home"),
    listing("gone", { moderatedAt: iso(2) }),
    listing("theirs", { authorId: at(world, "blocked") }),
    listing("nobodys", { authorId: null, sqft: 700 }),
  ]).catch((error) => {
    throw new Error(`home_listing: ${error.message}`);
  });
  await insert(world.db, "home_listing_price_change", [
    {
      id: at(world, "change"),
      listingId: at(world, "home"),
      oldCents: 110_000,
      newCents: 100_000,
      source: "author",
      changedAt: iso(3),
    },
  ]);
  await insert(
    world.db,
    "custom_feed",
    [
      ["list", member, "list"],
      ["feed", member, "feed"],
      ["others", other, "list"],
    ].map(([name, ownerId, kind]) => ({
      id: at(world, name!),
      ownerId,
      kind,
      name: name!,
      updatedAt: iso(1),
    })),
  );
  await insert(world.db, "custom_feed_leave", [
    { feedId: at(world, "list"), userId: at(world, "left") },
  ]);
  await insert(world.db, "library_document", [
    {
      id: at(world, "book"),
      slug: at(world, "book").toLowerCase(),
      title: "A book",
      pdfKey: "k",
    },
  ]);
  await insert(world.db, "ladder_company", [
    {
      id: at(world, "company"),
      name: "Catalogue Co",
      normalizedName: `catalogue ${member.slice(0, 8).toLowerCase()}`,
      industry: "i",
      firmType: "f",
    },
  ]);
  const job = (name: string, ownerId: string | null) => ({
    id: at(world, name),
    companyId: at(world, "company"),
    ownerId,
    title: `J ${name}`,
    normalizedTitle: "j",
    sourcePlatform: "manual",
    sourceUrl: "",
    originalPostingUrl: name === "job" ? "https://example.test/j" : "",
    dedupeHash: at(world, name),
    applicationDeadline: name === "job" ? iso(20) : null,
  });
  await insert(world.db, "ladder_job", [
    job("job", null),
    job("theirjob", other),
  ]);
  return {};
}

type Query = { text: string; values?: unknown[] };

interface Write {
  method: string;
  route: string;
  /** The address the keys are asked with, then every other. */
  paths: (world: World) => string[];
  bodies?: (world: World) => unknown[];
  before: (world: World) => Promise<unknown>;
  rows: (world: World) => Query[];
  unstable?: string[];
}

/** The owner's budget is each process's own, so it is not met here: fewer than it of each are asked. */
function write(one: Write): Case[] {
  const shared = {
    endpoint: `${one.method} ${one.route}`,
    before: async (world: World) => {
      await forgetSpent();
      await one.before(world);
    },
    rows: one.rows,
    unstable: ["request_id", ...(one.unstable ?? [])],
  };
  return [
    {
      ...shared,
      paths: (world) => [one.paths(world)[0]!],
      bodies: one.bodies && ((world) => [one.bodies!(world)[0]]),
      headers: (world) => [...presented(world), writer(world)],
      readers: ["nobody", "member"],
      // A test key answers with an id made up for it.
      unstable: [...shared.unstable, "id"],
    },
    {
      ...shared,
      paths: one.paths,
      bodies: one.bodies,
      headers: (world) => [writer(world)],
      readers: ["member"],
    },
  ];
}

async function highlights(world: World) {
  const { member, other } = world.ids;
  const doc = at(world, "book").toLowerCase();
  const all = [at(world, "h1"), at(world, "h2"), at(world, "h3")];
  await world.db.query(
    `delete from reading_highlight_passage where "highlightId" = any($1)`,
    [all],
  );
  await world.db.query(`delete from reading_highlight where id = any($1)`, [
    all,
  ]);
  await world.db.query(`delete from reading_passage_stat where "docKey" = $1`, [
    doc,
  ]);
  await world.db.query(`delete from sync_tombstone where "userId" = $1`, [
    member,
  ]);
  await insert(
    world.db,
    "reading_highlight",
    all.map((id, i) => ({
      id,
      userId: i === 2 ? other : member,
      docKind: "library",
      docKey: doc,
      exact: `quote ${i}`,
      start: i,
      end: i + 5,
      isPublic: i === 0,
      note: i === 1 ? "n" : null,
      createdAt: iso(2),
      updatedAt: iso(2),
    })),
  );
  await insert(world.db, "reading_passage_stat", [
    {
      id: at(world, "stat"),
      docKind: "library",
      docKey: doc,
      passage: "p",
      sample: "s",
      readers: 2,
      updatedAt: iso(2),
    },
  ]);
  await insert(world.db, "reading_highlight_passage", [
    { highlightId: all[0], statId: at(world, "stat"), userId: member },
  ]);
}

const highlightRows = (world: World): Query[] => [
  {
    text: `select id, note, "isPublic", "updatedAt" > '2026-12-30' as touched from reading_highlight where id like $1 order by id`,
    values: [`${at(world, "h")}%`],
  },
  {
    text: `select "highlightId", "statId" from reading_highlight_passage where "statId" = $1`,
    values: [at(world, "stat")],
  },
  {
    text: `select readers from reading_passage_stat where id = $1`,
    values: [at(world, "stat")],
  },
  {
    text: `select kind, "entityId" from sync_tombstone where "userId" = $1 order by id`,
    values: [world.ids.member],
  },
];
const highlightPaths = (world: World) =>
  [
    at(world, "h1"),
    at(world, "h2"),
    at(world, "h3"),
    "none",
    "x".repeat(65),
  ].map((id) => `/api/v1/me/highlights/${id}`);

async function shelf(world: World) {
  const { member } = world.ids;
  await world.db.query(`delete from sync_tombstone where "userId" = $1`, [
    member,
  ]);
  await insert(world.db, "reading_shelf_entry", [
    {
      id: at(world, "shelf"),
      userId: member,
      docSlug: at(world, "book").toLowerCase(),
      title: "A book",
      shelf: "want",
      updatedAt: iso(1),
    },
  ]);
}

async function home(world: World, saved: boolean) {
  const { member } = world.ids;
  await world.db.query(`delete from home_favorite where "userId" = $1`, [
    member,
  ]);
  if (saved)
    await insert(world.db, "home_favorite", [
      {
        id: at(world, "fav"),
        userId: member,
        listingId: at(world, "home"),
        note: "old",
        createdAt: iso(4),
      },
    ]);
}
const homeRows = (world: World): Query[] => [
  {
    text: `select "listingId", note, "priceAlerts" from home_favorite where "userId" = $1 order by "listingId"`,
    values: [world.ids.member],
  },
];
const homePaths = (world: World) =>
  ["home", "gone", "theirs", "nobodys", "none"].map(
    (name) => `/api/v1/me/homes/saved/${at(world, name)}`,
  );

async function watched(world: World) {
  const { member } = world.ids;
  await world.db.query(
    `delete from rmhtube_watch_later where "userId" = any($1) and url <> all($2)`,
    [Object.values(world.ids), ["kept", "1", "2"].map((end) => `https://example.test/${end}`)],
  );
  await insert(world.db, "rmhtube_watch_later", [
    {
      id: at(world, "v").slice(-40),
      userId: member,
      url: "https://example.test/kept",
      title: "kept",
      createdAt: iso(1),
    },
  ]);
}

async function notices(world: World) {
  const { member, other } = world.ids;
  await insert(
    world.db,
    "notification",
    [1, 2, 3].map((n) => ({
      id: at(world, `n${n}`),
      userId: n === 3 ? other : member,
      type: "FOLLOW",
      createdAt: iso(n),
    })),
  );
  // All of the member's are read but one, whatever other seeds gave them: "before" reaches every one.
  await world.db.query(
    `update notification set read = (id <> all($2)) where "userId" = any($1)`,
    [
      [member, other],
      [at(world, "n1"), at(world, "n3")],
    ],
  );
  if (process.env.REDIS_URL) {
    const redis = new Redis(process.env.REDIS_URL);
    await redis.set(`notif:unread:${member}`, "1", "PX", 60_000);
    await redis.quit();
  }
}

async function members(world: World) {
  const list = at(world, "list");
  await world.db.query(`delete from custom_feed_member where "feedId" = $1`, [
    list,
  ]);
  await insert(world.db, "custom_feed_member", [
    { feedId: list, userId: at(world, "friend"), addedAt: iso(1) },
    { feedId: list, userId: world.ids.admin, addedAt: iso(1) },
  ]);
}
const handle = ({ ids }: World, name: string) =>
  `w_${name}_${ids.member.slice(0, 10).toLowerCase()}`;

async function applications(world: World) {
  const { member, other } = world.ids;
  const mine = at(world, "app");
  await world.db.query(
    `delete from ladder_application where "userId" = any($1)`,
    [[member, other]],
  );
  await world.db.query(
    `delete from ladder_job where "ownerId" = $1 and title like 'Own %'`,
    [member],
  );
  await world.db.query(`delete from ladder_company where "ownerId" = $1`, [
    member,
  ]);
  await world.db.query(`delete from ladder_user_prefs where "userId" = $1`, [
    member,
  ]);
  await insert(world.db, "ladder_application", [
    {
      id: mine,
      userId: member,
      jobId: at(world, "job"),
      status: "planning",
      notes: "old",
      appliedDate: iso(1),
      updatedAt: iso(1),
    },
    {
      id: at(world, "theirapp"),
      userId: other,
      jobId: at(world, "job"),
      updatedAt: iso(1),
    },
    // On another member's own job, which is nobody else's to see.
    {
      id: at(world, "hidden"),
      userId: member,
      jobId: at(world, "theirjob"),
      updatedAt: iso(1),
    },
  ]);
}
const applicationRows = (world: World): Query[] => [
  {
    text: `select "userId", status, "appliedDate", "followUpDate", "interviewDates", notes from ladder_application
      where "userId" = any($1) order by "userId", notes, status`,
    values: [[world.ids.member, world.ids.other]],
  },
  {
    text: `select type, "fromStatus", "toStatus", data from ladder_application_event where "userId" = $1 order by "createdAt", id`,
    values: [world.ids.member],
  },
  {
    text: `select j.title, j."normalizedTitle", j."programType", j."locationRaw", j."remoteStatus", j."employmentType",
      j."applicationDeadline", j."sourceUrl", j."originalPostingUrl", j.status, j."sourcePlatform",
      j."dedupeHash" = 'own:' || j.id as hashed, j."compensationMin", j."payCurrency", j."payPeriod",
      c.name, c."normalizedName", c.industry, c."firmType", c.enabled
      from ladder_job j join ladder_company c on c.id = j."companyId" where j."ownerId" = $1 order by j.title`,
    values: [world.ids.member],
  },
  {
    text: `select count(*) from ladder_user_prefs where "userId" = $1`,
    values: [world.ids.member],
  },
];

/** A room's code of this run: six capitals or digits. */
const code = ({ ids }: World, n: number) =>
  `${createHash("sha256").update(ids.member).digest("hex").slice(0, 5)}${n}`.toUpperCase();

async function parties(world: World) {
  const { member, other } = world.ids;
  const soon = new Date(Date.now() + 5 * 60_000).toISOString().slice(0, -1);
  const later = "2030-01-01T00:00:00";
  const room = (n: number, more: Record<string, unknown> = {}) => ({
    id: code(world, n),
    name: `  P ${n} `,
    hostId: other,
    scheduledFor: later,
    updatedAt: iso(1),
    ...more,
  });
  await insert(world.db, "rmhtube_room", [
    room(1),
    room(2, { isPublic: false }),
    room(3, { closedAt: iso(1) }),
    room(4, { moderatedAt: iso(1) }),
    room(5, { hostId: at(world, "blocked") }),
    room(6, { scheduledFor: soon, name: "  " }),
    room(7, { scheduledFor: null }),
    room(8, { scheduledFor: "2026-01-01T00:00:00" }),
  ]);
  await world.db.query(
    `delete from rmhtube_room_rsvp where "roomId" = any($1)`,
    [[1, 2, 3, 4, 5, 6, 7, 8].map((n) => code(world, n))],
  );
  // Going already to the one a block hides, which may still be left.
  await insert(world.db, "rmhtube_room_rsvp", [
    { roomId: code(world, 5), userId: member },
  ]);
}

async function tournaments(world: World) {
  const { member, other } = world.ids;
  const names = ["open", "early", "plain", "live", "stranger"];
  await world.db.query(`delete from tournament where id = any($1)`, [
    names.map((name) => at(world, `t-${name}`)),
  ]);
  const one = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, `t-${name}`),
    name,
    gameId: "g",
    createdById: other,
    startsAt: "2026-01-01T00:00:00",
    checkInMinutes: 30,
    status: "REGISTRATION",
    updatedAt: iso(1),
    ...more,
  });
  await insert(world.db, "tournament", [
    one("open"),
    one("early", { startsAt: "2030-01-01T00:00:00" }),
    one("plain", { checkInMinutes: null }),
    one("live", { status: "LIVE" }),
    one("stranger"),
  ]);
  const entrant = (name: string, userId: string) => ({
    id: at(world, `e-${name}-${userId === member ? "m" : "o"}`),
    tournamentId: at(world, `t-${name}`),
    userId,
  });
  await insert(world.db, "tournament_entrant", [
    entrant("open", member),
    entrant("early", member),
    entrant("plain", member),
    entrant("live", member),
    entrant("live", other),
    entrant("stranger", other),
  ]);
  const match = (slot: number, more: Record<string, unknown> = {}) => ({
    id: at(world, `m${slot}`),
    tournamentId: at(world, "t-live"),
    round: 1,
    slot,
    entrantAId: at(world, "e-live-m"),
    entrantBId: at(world, "e-live-o"),
    state: "READY",
    claimedAt: iso(2),
    claimedById: member,
    claimedWinnerId: at(world, "e-live-m"),
    updatedAt: iso(1),
    ...more,
  });
  await insert(world.db, "tournament_match", [
    match(1),
    match(2, { claimedById: other }),
    match(3, { claimedAt: null }),
    match(4, { disputedAt: iso(3) }),
    match(5, { state: "COMPLETE" }),
    match(6, { state: "CANCELLED" }),
    match(7, { entrantBId: null }),
  ]);
}
const tournamentRows = (world: World): Query[] => [
  {
    text: `select t.id, t."updatedAt" > '2026-12-30' as touched, e.id as entrant, e."checkedInAt" is not null as here
      from tournament t join tournament_entrant e on e."tournamentId" = t.id where t.id like $1 order by 1, 3`,
    values: [`${at(world, "t-")}%`],
  },
  {
    text: `select id, "claimedAt", "claimedById", "claimedWinnerId", "disputedAt" from tournament_match
      where "tournamentId" = $1 order by id`,
    values: [at(world, "t-live")],
  },
];

async function drafts(world: World) {
  const { member, other } = world.ids;
  const draft = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, `s-${name}`),
    userId: member,
    content: name,
    updatedAt: iso(1),
    ...more,
  });
  await insert(world.db, "scheduled_post", [
    draft("draft"),
    draft("sealed", { isCapsule: true }),
    draft("out", { publishedId: "p" }),
    draft("theirs", { userId: other }),
  ]);
}

async function decks(world: World) {
  const { member, other } = world.ids;
  await world.db.query(
    `delete from flashcard_deck where "userId" = $1 and title like 'Made%'`,
    [member],
  );
  const deck = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, `d-${name}`),
    userId: member,
    title: name,
    description: "d",
    createdAt: iso(1),
    updatedAt: iso(1),
    ...more,
  });
  await world.db.query(`delete from flashcard_deck where id like $1`, [
    `${at(world, "d-")}%`,
  ]);
  await insert(world.db, "flashcard_deck", [
    deck("mine", { cardCount: 2 }),
    deck("removed", { moderatedAt: iso(2) }),
    deck("theirs", { userId: other }),
  ]);
  await insert(world.db, "flashcard", [
    {
      id: at(world, "c1"),
      deckId: at(world, "d-mine"),
      front: "f",
      back: "b",
      position: 0,
    },
    {
      id: at(world, "c2"),
      deckId: at(world, "d-mine"),
      front: "f",
      back: "b",
      position: 1,
    },
  ]);
}
const deckRows = (world: World): Query[] => [
  {
    text: `select title, description, "isPublic", "cardCount" from flashcard_deck where "userId" = any($1) order by title`,
    values: [[world.ids.member, world.ids.other]],
  },
];

export function writeCases(): Case[] {
  const fixed =
    (...bodies: unknown[]) =>
    () =>
      bodies;
  return [
    ...write({
      method: "PATCH",
      route: "/api/v1/me/highlights/$id",
      paths: highlightPaths,
      bodies: fixed(
        { isPublic: false, note: "new" },
        { isPublic: true },
        { note: null },
        { note: "" },
        { note: "x".repeat(2001) },
        { note: 1 },
        { isPublic: "yes" },
        { other: 1 },
        { note: "a", a: 1, b: 2 },
        {},
        [],
        "nonsense",
      ),
      before: highlights,
      rows: highlightRows,
    }),
    ...write({
      method: "DELETE",
      route: "/api/v1/me/highlights/$id",
      paths: highlightPaths,
      before: highlights,
      rows: highlightRows,
    }),
    ...write({
      method: "DELETE",
      route: "/api/v1/me/shelves/$slug",
      paths: (world) =>
        [
          at(world, "book").toLowerCase(),
          "none",
          "a%20b",
          "x".repeat(201),
        ].map((slug) => `/api/v1/me/shelves/${slug}`),
      before: shelf,
      rows: ({ ids }) => [
        {
          text: `select "docSlug" from reading_shelf_entry where "userId" = $1`,
          values: [ids.member],
        },
        {
          text: `select kind, "entityId" from sync_tombstone where "userId" = $1 order by id`,
          values: [ids.member],
        },
      ],
    }),
    ...write({
      method: "PUT",
      route: "/api/v1/me/homes/saved/$listingId",
      paths: homePaths,
      bodies: fixed(
        { note: " a\r\nb\u0007 ", priceAlerts: false },
        "",
        {},
        { note: null },
        { note: "  " },
        { note: "x".repeat(1001) },
        { note: 3 },
        { priceAlerts: 1 },
        { lat: 1 },
        "nonsense",
      ),
      before: (world) => home(world, false),
      rows: homeRows,
    }),
    ...write({
      method: "DELETE",
      route: "/api/v1/me/homes/saved/$listingId",
      paths: homePaths,
      before: (world) => home(world, true),
      rows: homeRows,
    }),
    ...write({
      method: "POST",
      route: "/api/v1/me/rmhtube/watch-later",
      paths: () => ["/api/v1/me/rmhtube/watch-later"],
      bodies: fixed(
        { url: "  HTTPS://Example.TEST/new?a=1#later " },
        { url: "https://example.test/kept", title: "other" },
        { url: "https://example.test/t", title: "  named  " },
        { url: "https://example.test/t", title: "" },
        { url: "https://user@[::1]:8/x" },
        { url: "mailto:a@example.test" },
        { url: "nonsense" },
        { url: `https://example.test/${"x".repeat(2040)}` },
        { url: "https://example.test/x", title: "t".repeat(257) },
        { url: 1 },
        {},
        "null",
      ),
      before: watched,
      rows: ({ ids }) => [
        {
          text: `select url, title from rmhtube_watch_later where "userId" = $1 order by url`,
          values: [ids.member],
        },
      ],
      unstable: ["id"],
    }),
    ...write({
      method: "POST",
      route: "/api/v1/me/notifications/read",
      paths: () => ["/api/v1/me/notifications/read"],
      bodies: (world) => [
        { ids: ["n1", "n2", "n3", "n1"].map((n) => at(world, n)) },
        { before: "2026-12-01T12:00:00Z" },
        { before: "2030-01-01" },
        { before: "x" },
        { before: "x".repeat(41) },
        { ids: [] },
        { ids: [""] },
        { ids: [1] },
        { ids: "a" },
        { ids: Array.from({ length: 101 }, (_, i) => `${i}`) },
        { ids: ["a"], before: "2030-01-01" },
        { before: "2030-01-01", x: 1 },
        {},
        [],
        "nonsense",
      ],
      before: notices,
      rows: (world) => [
        {
          text: `select id, read from notification where id like $1 order by id`,
          values: [`${at(world, "n")}%`],
        },
      ],
    }),
    ...write({
      method: "PUT",
      route: "/api/v1/me/feeds/$id/members",
      paths: (world) =>
        ["list", "feed", "others", "none"]
          .map((name) => `/api/v1/me/feeds/${at(world, name)}/members`)
          .concat(`/api/v1/me/feeds/${"x".repeat(65)}/members`),
      bodies: (world) => [
        {
          handles: [
            `@${handle(world, "friend").toUpperCase()}`,
            handle(world, "friend"),
            handle(world, "blocked"),
            handle(world, "left"),
            handle(world, "leaving"),
            handle(world, "banned"),
            "nobody_here",
            "%",
            "@",
          ],
        },
        { handles: [] },
        { handles: [" "] },
        { handles: [2] },
        { handles: ["x".repeat(51)] },
        { handles: Array.from({ length: 501 }, (_, i) => `h${i}`) },
        { handles: [], more: 1 },
        {},
        "nonsense",
      ],
      before: members,
      rows: (world) => [
        {
          text: `select "userId" from custom_feed_member where "feedId" = $1 order by "userId"`,
          values: [at(world, "list")],
        },
      ],
    }),
    ...write({
      method: "PATCH",
      route: "/api/v1/me/ladder/applications/$id",
      paths: (world) =>
        ["app", "theirapp", "hidden", "none"].map(
          (name) => `/api/v1/me/ladder/applications/${at(world, name)}`,
        ),
      bodies: fixed(
        {
          status: "applied",
          appliedDate: "2026-12-02",
          followUpDate: "2026-12-03T10:00:00+0200",
          interviewDates: ["2026-12-05T09:30:00Z"],
          notes: "new",
        },
        { status: "planning" },
        { appliedDate: null, notes: null },
        { interviewDates: [] },
        { status: "nope" },
        { appliedDate: "soon" },
        { appliedDate: "2026-12-02T10:00" },
        { interviewDates: Array.from({ length: 26 }, () => "2026-12-02") },
        { notes: "x".repeat(2001) },
        { offer: 1 },
        {},
        "nonsense",
      ),
      before: applications,
      rows: applicationRows,
    }),
    ...write({
      method: "POST",
      route: "/api/v1/me/ladder/own-jobs",
      paths: () => ["/api/v1/me/ladder/own-jobs"],
      bodies: fixed(
        {
          title: "  Own   Analyst [NYC] (R-12) ",
          company: "Acme Capital Markets, Inc.",
          link: " HTTPS://Example.test/a b ",
          location: "  New   York ",
          remoteStatus: "hybrid",
          employmentType: "full_time",
          deadline: "2026-12-31",
        },
        { title: "Own two", company: "Partners Group", link: null },
        { title: "Own three", company: "&&&", location: "  " },
        { title: "Own", company: "c", link: "ftp://example.test" },
        { title: "Own", company: "c", link: "https://u:p@example.test" },
        { title: "Own", company: "c", deadline: "2026-02-30" },
        { title: "Own", company: "c", remoteStatus: "moon" },
        { title: " ", company: "c" },
        { title: "Own", company: "c", payMin: 1 },
        { title: "Own" },
        "nonsense",
      ),
      before: applications,
      rows: applicationRows,
      unstable: ["id"],
    }),
    ...write({
      method: "PUT",
      route: "/api/v1/rmhtube/parties/$id/going",
      paths: (world) =>
        [1, 2, 3, 4, 5, 6, 7, 8]
          .map((n) => code(world, n))
          .concat(code(world, 1).toLowerCase(), "ZZZZZ9", "short")
          .map((id) => `/api/v1/rmhtube/parties/${id}/going`),
      bodies: fixed(
        { going: true },
        { going: false },
        { going: 1 },
        {},
        "nonsense",
      ),
      before: parties,
      rows: (world) => [
        {
          text: `select "roomId", "userId", "remindedAt" is not null as reminded, "startedNotifiedAt" is not null as told
            from rmhtube_room_rsvp where "userId" = $1 and "roomId" = any($2) order by 1`,
          values: [
            world.ids.member,
            [1, 2, 3, 4, 5, 6, 7, 8].map((n) => code(world, n)),
          ],
        },
      ],
    }),
    ...write({
      method: "POST",
      route: "/api/v1/tournaments/$id/check-in",
      paths: (world) =>
        ["open", "early", "plain", "live", "stranger", "none"]
          .map((name) => `/api/v1/tournaments/${at(world, `t-${name}`)}/check-in`)
          .concat(`/api/v1/tournaments/${"x".repeat(65)}/check-in`),
      before: tournaments,
      rows: tournamentRows,
    }),
    ...write({
      method: "POST",
      route: "/api/v1/tournaments/$id/matches/$matchId/claim/withdraw",
      paths: (world) =>
        ["m1", "m2", "m3", "m4", "m5", "m6", "m7", "none"]
          .map(
            (name) =>
              `/api/v1/tournaments/${at(world, "t-live")}/matches/${at(world, name)}/claim/withdraw`,
          )
          .concat(
            `/api/v1/tournaments/${at(world, "t-open")}/matches/${at(world, "m1")}/claim/withdraw`,
          ),
      before: tournaments,
      rows: tournamentRows,
    }),
    ...write({
      method: "DELETE",
      route: "/api/v1/me/scheduled/$id",
      paths: (world) =>
        ["draft", "sealed", "out", "theirs", "none"]
          .map((name) => `/api/v1/me/scheduled/${at(world, `s-${name}`)}`)
          .concat(`/api/v1/me/scheduled/${"x".repeat(65)}`),
      before: drafts,
      rows: (world) => [
        {
          text: `select id from scheduled_post where id like $1 order by id`,
          values: [`${at(world, "s-")}%`],
        },
      ],
    }),
    ...write({
      method: "POST",
      route: "/api/v1/me/decks",
      paths: () => ["/api/v1/me/decks"],
      bodies: fixed(
        { title: "  Made one  ", description: " d ", isPublic: true },
        { title: "Made two", description: "  " },
        { title: "  " },
        { title: "x".repeat(101) },
        { title: "Made", description: "x".repeat(501) },
        { title: "Made", isPublic: "no" },
        { title: "Made", cards: [] },
        {},
        "nonsense",
      ),
      before: decks,
      rows: deckRows,
      unstable: ["id"],
    }),
    ...write({
      method: "PATCH",
      route: "/api/v1/me/decks/$id",
      paths: (world) =>
        ["mine", "removed", "theirs", "none"]
          .map((name) => `/api/v1/me/decks/${at(world, `d-${name}`)}`)
          .concat(`/api/v1/me/decks/${"x".repeat(65)}`),
      bodies: fixed(
        { title: "Made new", isPublic: true },
        { description: "" },
        { isPublic: false },
        { title: "" },
        {},
        { other: 1 },
        "nonsense",
      ),
      before: decks,
      rows: deckRows,
    }),
  ];
}
