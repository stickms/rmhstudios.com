import type { Domain, World } from "./cases";
import { club, clubId } from "./club";
import { insert } from "./insert";
import { ago } from "./rows";

const id = (world: World, name: string) => clubId(world, `event-${name}`);
/** `member` hosts all. `other` helps run `open` and `shut`, and is only invited to `asked`. */
const EVENTS = [
  "open",
  "asked",
  "draft",
  "private",
  "shut",
  "repeating",
] as const;

async function reset(world: World) {
  const { db, ids } = world;
  const events = EVENTS.map((name) => id(world, name));
  await db.query(`delete from event_cohost where "eventId" = any($1)`, [
    events,
  ]);
  await db.query(
    `delete from notification where "entityType" = 'event_cohost' and "entityId" = any($1)`,
    [events],
  );
  await db.query(`delete from rsvp where "eventId" = any($1)`, [events]);
  await db.query(`delete from event_update where "eventId" = any($1)`, [
    events,
  ]);
  await insert(
    db,
    "rsvp",
    EVENTS.flatMap((name) =>
      [ids.admin, ids.banned].map((userId, i) => ({
        id: id(world, `${name}-rsvp${i}`),
        eventId: id(world, name),
        userId,
        status: "waitlist",
        occurrenceAt: "1970-01-01T00:00:00",
        waitlistedAt: `2026-01-01T00:0${1 - i}:00`,
      })),
    ),
  );
  await insert(
    db,
    "event_update",
    EVENTS.flatMap((name) =>
      [
        ["old", ids.member, "2026-01-01T00:00:00", null],
        ["fresh", ids.other, ago(1, "minute").toISOString(), null],
        ["gone", ids.member, "2026-01-02T00:00:00", "2026-01-03T00:00:00"],
      ].map(([which, authorId, createdAt, deletedAt]) => ({
        id: id(world, `${name}-${which}`),
        eventId: id(world, name),
        authorId,
        body: `${which} "news" 👍`,
        createdAt,
        deletedAt,
      })),
    ),
  );
  await insert(
    db,
    "event_cohost",
    (["open", "shut", "asked"] as const).map((name) => ({
      eventId: id(world, name),
      userId: ids.other,
      status: name === "asked" ? "invited" : "accepted",
    })),
  );
}

const rows = (world: World) => {
  const events = EVENTS.map((name) => id(world, name));
  return [
    {
      text: `select "eventId", "userId", status from event_cohost where "eventId" = any($1) order by 1, 2`,
      values: [events],
    },
    {
      text: `select "eventId", "userId", status from rsvp where "eventId" = any($1) order by 1, 2`,
      values: [events],
    },
    {
      text: `select id, "deletedAt" is null as live from event_update where "eventId" = any($1) order by id`,
      values: [events],
    },
  ];
};

const told = (world: World) => ({
  text: `select "userId", "actorId", preview, link from notification
    where "entityType" = 'event_cohost' and "entityId" = any($1) order by 1, 2, 3`,
  values: [EVENTS.map((name) => id(world, name))],
});

const paths = (suffix: string) => (world: World) =>
  [...EVENTS, "none"].map((name) => `/api/events/${id(world, name)}/${suffix}`);

export const events: Domain = {
  name: "events",
  async seed(world) {
    await club(world, "evented");
    const { db, ids } = world;
    await insert(
      db,
      "event",
      EVENTS.map((name) => ({
        id: id(world, name),
        owner: "USER",
        hostId: ids.member,
        communityId: name === "shut" ? clubId(world, "eventedshut") : null,
        title: `Event ${name}`,
        startsAt: name === "asked" ? "2026-01-01" : "2099-01-01",
        visibility:
          name === "draft"
            ? "DRAFT"
            : name === "private"
              ? "PRIVATE"
              : "PUBLIC",
        recurrence: name === "repeating" ? "W" : null,
        updatedAt: "2026-01-01",
      })),
    );
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/events/$id/updates", paths: paths("updates") },
    {
      endpoint: "DELETE /api/events/$id/updates/$updateId",
      paths: (world) =>
        ["open-old", "open-fresh", "open-gone", "none"].map(
          (update) =>
            `/api/events/${id(world, "open")}/updates/${id(world, update)}`,
        ),
      before: reset,
      rows,
    },
    { endpoint: "GET /api/events/$id/waitlist", paths: paths("waitlist") },
    {
      endpoint: "DELETE /api/events/$id/waitlist",
      paths: (world) => [
        ...["open", "shut", "repeating", "none"].map(
          (name) =>
            `/api/events/${id(world, name)}/waitlist?userId=${world.ids.admin}`,
        ),
        `/api/events/${id(world, "open")}/waitlist`,
        `/api/events/${id(world, "open")}/waitlist?userId=`,
      ],
      before: reset,
      rows,
    },
    { endpoint: "GET /api/events/$id/cohosts", paths: paths("cohosts") },
    {
      endpoint: "DELETE /api/events/$id/cohosts",
      paths: (world) => [
        ...["open", "asked", "draft", "shut", "none"].map(
          (name) =>
            `/api/events/${id(world, name)}/cohosts?userId=${world.ids.other}`,
        ),
        `/api/events/${id(world, "open")}/cohosts?userId=nobody`,
        `/api/events/${id(world, "open")}/cohosts`,
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/events/$id/cohosts",
      paths: (world) =>
        ["open", "asked", "draft", "private", "shut", "none"].map(
          (name) => `/api/events/${id(world, name)}/cohosts`,
        ),
      bodies: (world) => [
        { userId: world.ids.admin },
        { userId: world.ids.other },
        { userId: world.ids.member },
        { userId: world.ids.banned },
        { userId: "nothing" },
        {},
      ],
      before: reset,
      atOnce: true,
      rows: (world) => [...rows(world), told(world)],
    },
    {
      endpoint: "POST /api/events/$id/cohosts/respond",
      paths: (world) =>
        ["open", "asked", "draft", "shut", "none"].map(
          (name) => `/api/events/${id(world, name)}/cohosts/respond`,
        ),
      bodies: [{ accept: true }, { accept: false }, { accept: 1 }, {}],
      before: reset,
      atOnce: true,
      rows: (world) => [...rows(world), told(world)],
    },
  ],
};
