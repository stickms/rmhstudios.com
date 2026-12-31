import type { Domain, World } from "./cases";
import { put } from "./put";

const VIDEO = "https://video.rust.test/watch?v=1";
const OTHER_VIDEO = "https://video.rust.test/watch?v=2";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const query = (url: string) => `url=${encodeURIComponent(url)}`;
/** A room code of six that is of this run. */
const code = (world: World, n: number) =>
  `${world.ids.member.replace(/[^a-z0-9]/gi, "").slice(-5)}${n}`.toUpperCase();

/** What the writes below change, as it was. */
async function restore(world: World) {
  const { db } = world;
  const { member, other, admin, banned } = world.ids;
  const readers = [member, other, admin, banned];
  for (const table of [
    "rmhtube_timed_comment",
    "rmhtube_commentary_track",
    "rmhtube_watch_later",
    "rmhtube_watch_day",
    "rmhtube_user_stats",
    "rmhtube_room_rsvp",
  ])
    await db.query(`delete from ${table} where "userId" = any($1)`, [readers]);
  await db.query(
    `delete from rmhtube_subscription where "subscriberId" = any($1) or "channelId" = any($1)`,
    [readers],
  );
  await seedRows(world);
}

async function seedRows(world: World) {
  const { member, other, admin } = world.ids;
  const comment = (name: string, more: Record<string, unknown>) => ({
    id: at(world, name),
    mediaUrl: VIDEO,
    userId: member,
    atSec: 3,
    body: `Said "${name}" é👍`,
    createdAt: new Date("2026-01-01T00:00:00Z"),
    ...more,
  });
  await put(world, "rmhtube_timed_comment", [
    comment("tc-1", {}),
    comment("tc-2", { userId: other }),
    comment("tc-3", { atSec: 0, userId: admin }),
    ...Array.from({ length: 100 }, (_, n) =>
      comment(`tc-a${n}`, { userId: admin, mediaUrl: OTHER_VIDEO, atSec: n }),
    ),
  ]);
  const track = (name: string, more: Record<string, unknown>) => ({
    id: at(world, name),
    mediaUrl: VIDEO,
    userId: member,
    title: `Track ${name}`,
    lines: JSON.stringify([
      { t: 1.5, text: "one" },
      { t: 2, text: "é" },
    ]),
    createdAt: new Date("2026-01-01T00:00:00Z"),
    ...more,
  });
  await put(world, "rmhtube_commentary_track", [
    track("ct-1", {}),
    track("ct-2", { userId: other, createdAt: new Date("2026-02-01Z") }),
    ...[1, 2, 3, 4, 5].map((n) =>
      track(`ct-a${n}`, { userId: admin, mediaUrl: OTHER_VIDEO }),
    ),
  ]);
  const later = (name: string, userId: string, url: string) => ({
    id: at(world, name),
    userId,
    url,
    title: name,
    createdAt: new Date("2026-01-01T00:00:00Z"),
  });
  await put(world, "rmhtube_watch_later", [
    later("wl-1", member, VIDEO),
    later("wl-2", member, OTHER_VIDEO),
    later("wl-3", other, VIDEO),
    // A full list, whose oldest goes.
    ...Array.from({ length: 200 }, (_, n) =>
      later(`wl-a${n}`, admin, `https://video.rust.test/${n}`),
    ),
  ]);
  const today = (back: number) =>
    new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10);
  await put(world, "rmhtube_user_stats", [
    {
      userId: member,
      totalWatchTimeMinutes: 90,
      videosWatched: 4,
      reactionsUsed: 2,
      updatedAt: new Date("2026-01-01Z"),
    },
    {
      userId: admin,
      paused: true,
      pausedAt: new Date("2026-01-01Z"),
      updatedAt: new Date("2026-01-01Z"),
    },
  ]);
  await put(
    world,
    "rmhtube_watch_day",
    [0, 1, 29, 30, 45].map((back) => ({
      userId: member,
      day: today(back),
      minutes: back === 1 ? -3 : back + 5,
    })),
  );
  const subscription = (subscriberId: string, channelId: string) => ({
    id: at(world, `sub-${subscriberId}-${channelId}`),
    subscriberId,
    channelId,
    createdAt: new Date("2026-01-01T00:00:00Z"),
  });
  await put(world, "rmhtube_subscription", [
    subscription(member, other),
    subscription(member, at(world, "gone")),
    subscription(member, at(world, "blocked")),
    subscription(member, admin),
    subscription(other, admin),
  ]);
}

export const tube: Domain = {
  name: "tube",
  async seed(world) {
    const { db } = world;
    const { member, other, admin } = world.ids;
    const person = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(world, name),
      name: `Host ${name}`,
      email: `${at(world, name)}@rust.test`,
      updatedAt: new Date(),
      ...more,
    });
    await put(world, "user", [
      person("gone", { deletionScheduledAt: new Date() }),
      person("blocked"),
      person("plain"),
      person("banned-host", { bannedUntil: new Date(Date.now() + 1e9) }),
    ]);
    await put(world, "user_block", [
      {
        id: at(world, "b1"),
        blockerId: at(world, "blocked"),
        blockedId: member,
      },
    ]);
    const soon = (minutes: number) => new Date(Date.now() + minutes * 60_000);
    const room = (n: number, more: Record<string, unknown>) => ({
      id: code(world, n),
      name: `  Party ${n} é `,
      hostId: other,
      scheduledFor: soon(600 + n),
      updatedAt: new Date(),
      ...more,
    });
    await put(world, "rmhtube_room", [
      room(1, { description: "Bring <snacks>" }),
      // Link only, of the member.
      room(2, { hostId: member, isPublic: false, name: " " }),
      room(3, { moderatedAt: new Date() }),
      room(4, { closedAt: new Date() }),
      room(5, { scheduledFor: soon(-60 * 5) }),
      room(6, { scheduledFor: soon(5), name: null }),
      room(7, { isPublic: false }),
      room(8, { scheduledFor: null }),
    ]);
    // Seven going, five of them shown.
    const guests = [admin, other, at(world, "plain")].concat(
      [1, 2, 3, 4].map((n) => at(world, `g${n}`)),
    );
    await put(
      world,
      "user",
      [1, 2, 3, 4].map((n) => person(`g${n}`)),
    );
    await put(
      world,
      "rmhtube_room_rsvp",
      guests.map((userId, n) => ({
        roomId: code(world, 1),
        userId,
        createdAt: new Date(Date.UTC(2026, 0, 1, 0, n)),
      })),
    );
    await db.query(
      `insert into rmhtube_heat_bucket ("mediaUrl", bucket, count) values ($1, 2, 5), ($1, 0, 1) on conflict do nothing`,
      [VIDEO],
    );
    await seedRows(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/rmhtube/timed-comments",
      paths: [
        query(VIDEO),
        query(` ${VIDEO}#t=4 `),
        query("https://video.rust.test/none"),
        query("not an address"),
        query(`https://video.rust.test/${"a".repeat(2100)}`),
        "",
      ].map((q) => `/api/rmhtube/timed-comments?${q}`),
    },
    {
      endpoint: "POST /api/rmhtube/timed-comments",
      paths: ["/api/rmhtube/timed-comments"],
      bodies: [
        { url: VIDEO, atSec: 7, body: " Hello é " },
        { url: `${VIDEO}#frag`, atSec: 0, body: "x".repeat(200) },
        // The admin has a hundred there.
        { url: OTHER_VIDEO, atSec: 1, body: "one more" },
        { url: VIDEO, atSec: 86_401, body: "a" },
        { url: VIDEO, atSec: 1.5, body: "a" },
        { url: VIDEO, atSec: 1, body: "  " },
        { url: VIDEO, atSec: 1, body: "x".repeat(201) },
        { url: "nothing", atSec: 1, body: "a" },
        {},
      ],
      before: restore,
      rows: () => [
        {
          text: `select id, "mediaUrl", "userId", "atSec", body from rmhtube_timed_comment order by "userId", "mediaUrl", "atSec", body`,
        },
      ],
    },
    {
      endpoint: "DELETE /api/rmhtube/timed-comments",
      paths: (world) =>
        [
          `id=${at(world, "tc-1")}`,
          `id=${at(world, "tc-2")}`,
          "id=nothing",
          "id=",
          `id=${"x".repeat(41)}`,
          "",
        ].map((q) => `/api/rmhtube/timed-comments?${q}`),
      before: restore,
      rows: () => [
        { text: "select id from rmhtube_timed_comment order by id" },
      ],
    },
    {
      endpoint: "GET /api/rmhtube/commentary",
      paths: (world) =>
        [
          query(VIDEO),
          query(OTHER_VIDEO),
          query("https://video.rust.test/none"),
          `id=${at(world, "ct-1")}`,
          `id=${at(world, "ct-1")}&${query(VIDEO)}`,
          `id=&${query(VIDEO)}`,
          "id=nothing",
          `id=${at(world, "ct-1")}&url=bad`,
          `id=${"x".repeat(41)}`,
          "url=bad",
          "",
        ].map((q) => `/api/rmhtube/commentary?${q}`),
    },
    {
      endpoint: "POST /api/rmhtube/commentary",
      paths: ["/api/rmhtube/commentary"],
      bodies: [
        {
          url: VIDEO,
          title: " Mine ",
          lines: [
            { t: 9, text: "later", more: 1 },
            { t: 0.25, text: " first " },
          ],
        },
        { url: OTHER_VIDEO, title: "Sixth", lines: [{ t: 1, text: "a" }] },
        { url: VIDEO, title: "", lines: [{ t: 1, text: "a" }] },
        { url: VIDEO, title: "a", lines: [] },
        { url: VIDEO, title: "a", lines: [{ t: -1, text: "a" }] },
        { url: VIDEO, title: "a", lines: [{ t: 1, text: " " }] },
        { url: VIDEO, title: "a", lines: [null] },
      ],
      before: restore,
      rows: () => [
        {
          text: `select id, "mediaUrl", "userId", title, lines::text from rmhtube_commentary_track order by "userId", "mediaUrl", title`,
        },
      ],
    },
    {
      endpoint: "GET /api/rmhtube/heat",
      paths: [query(VIDEO), query(OTHER_VIDEO), "url=bad", ""].map(
        (q) => `/api/rmhtube/heat?${q}`,
      ),
    },
    {
      endpoint: "GET /api/rmhtube/watch-later",
      paths: ["/api/rmhtube/watch-later"],
    },
    {
      endpoint: "POST /api/rmhtube/watch-later",
      paths: ["/api/rmhtube/watch-later"],
      bodies: [
        { url: "https://new.rust.test/a#b" },
        { url: "https://New.Rust.test:8080/a", title: " Named " },
        { url: VIDEO, title: "Another name" },
        { url: "mailto:someone@rust.test" },
        { url: VIDEO, title: "x".repeat(257) },
        { url: "bad" },
        {},
      ],
      before: restore,
      rows: () => [
        {
          text: `select id, "userId", url, title from rmhtube_watch_later order by "userId", url`,
        },
      ],
    },
    {
      endpoint: "DELETE /api/rmhtube/watch-later",
      paths: (world) =>
        [`id=${at(world, "wl-1")}`, `id=${at(world, "wl-3")}`, "id=no", ""].map(
          (q) => `/api/rmhtube/watch-later?${q}`,
        ),
      before: restore,
      rows: () => [{ text: "select id from rmhtube_watch_later order by id" }],
    },
    { endpoint: "GET /api/rmhtube/stats", paths: ["/api/rmhtube/stats"] },
    {
      endpoint: "DELETE /api/rmhtube/stats",
      paths: ["/api/rmhtube/stats"],
      before: restore,
      rows: () => [
        {
          text: `select "userId", "totalWatchTimeMinutes", "videosWatched", "reactionsUsed", paused, "pausedAt", "clearedAt", "updatedAt" from rmhtube_user_stats order by "userId"`,
        },
        {
          text: `select "userId", day, minutes from rmhtube_watch_day order by "userId", day`,
        },
      ],
    },
    {
      endpoint: "PUT /api/rmhtube/stats/pause",
      paths: ["/api/rmhtube/stats/pause"],
      bodies: [{ paused: true }, { paused: false }, { paused: "yes" }, {}],
      before: restore,
      rows: () => [
        {
          text: `select "userId", "totalWatchTimeMinutes", paused, "pausedAt", "updatedAt" from rmhtube_user_stats order by "userId"`,
        },
      ],
    },
    {
      endpoint: "PUT /api/rmhtube/subscribe/$channelId",
      paths: (world) =>
        [
          world.ids.other,
          world.ids.member,
          at(world, "plain"),
          at(world, "gone"),
          at(world, "blocked"),
          at(world, "banned-host"),
          "nobody",
        ].map((id) => `/api/rmhtube/subscribe/${id}`),
      before: restore,
      rows: () => [
        {
          text: `select "subscriberId", "channelId" from rmhtube_subscription order by 1, 2`,
        },
      ],
    },
    {
      endpoint: "DELETE /api/rmhtube/subscribe/$channelId",
      paths: (world) =>
        [world.ids.other, world.ids.admin, "nobody"].map(
          (id) => `/api/rmhtube/subscribe/${id}`,
        ),
      before: restore,
      rows: () => [
        {
          text: `select "subscriberId", "channelId" from rmhtube_subscription order by 1, 2`,
        },
      ],
    },
    {
      endpoint: "GET /api/rmhtube/subscriptions",
      paths: ["/api/rmhtube/subscriptions"],
    },
    { endpoint: "GET /api/rmhtube/parties", paths: ["/api/rmhtube/parties"] },
    {
      endpoint: "GET /api/rmhtube/parties/$roomId",
      paths: (world) =>
        [
          ...[1, 2, 3, 4, 5, 6, 7, 8].map((n) => code(world, n)),
          code(world, 1).toLowerCase(),
          "ZZZZZZ",
          "abc",
        ].map((id) => `/api/rmhtube/parties/${id}`),
    },
    ...(["PUT", "DELETE"] as const).map((method) => ({
      endpoint: `${method} /api/rmhtube/parties/$roomId/rsvp`,
      paths: (world: World) =>
        [...[1, 3, 4, 5, 6, 8].map((n) => code(world, n)), "ZZZZZZ", "abc"].map(
          (id) => `/api/rmhtube/parties/${id}/rsvp`,
        ),
      before: restore,
      rows: (world: World) => [
        {
          text: `select "roomId", "userId", "remindedAt" is null, "startedNotifiedAt" is null from rmhtube_room_rsvp where "roomId" = any($1) order by 1, 2`,
          values: [[1, 3, 4, 5, 6, 8].map((n) => code(world, n))],
        },
      ],
    })),
  ],
};
