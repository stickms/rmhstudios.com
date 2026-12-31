import type { Domain, World } from "./cases";
import { clubId } from "./club";
import { insert } from "./insert";

const id = (world: World, name: string) => clubId(world, `office-${name}`);
const BOOKINGS = ["first", "second", "canceled", "past"] as const;

export const officeHours: Domain = {
  name: "office-hours",
  async seed(world) {
    const { db, ids } = world;
    await insert(db, "office_hours_config", [
      {
        id: id(world, "config"),
        userId: ids.member,
        title: "Ask, me; anything\\",
        tz: "Europe/Paris",
        maxPerWeek: 3,
        updatedAt: "2026-01-01",
      },
    ]);
    await insert(
      db,
      "office_hours_window",
      [3, 1, 2].map((weekday) => ({
        id: id(world, `window${weekday}`),
        configId: id(world, "config"),
        weekday,
        startMinute: 60 * weekday,
        endMinute: 60 * weekday + 60,
      })),
    );
    await insert(
      db,
      "event",
      BOOKINGS.map((name, i) => ({
        id: id(world, name),
        owner: "USER",
        kind: "office-hours",
        visibility: "PRIVATE",
        hostId: name === "second" ? ids.other : ids.member,
        title: "Office hours",
        description: i ? "" : `Line, one;\r\nthen 👍 ${"long ".repeat(30)}`,
        startsAt: name === "past" ? "2026-01-01" : `2099-01-0${i + 1}T10:00:00`,
        endsAt: i ? null : "2099-01-01T10:30:00",
        canceledAt: name === "canceled" ? "2026-01-01" : null,
        updatedAt: "2026-01-01",
      })),
    );
    await insert(
      db,
      "rsvp",
      BOOKINGS.map((name) => ({
        id: id(world, `rsvp-${name}`),
        eventId: id(world, name),
        userId: name === "second" ? ids.member : ids.other,
        status: "going",
        occurrenceAt: "1970-01-01T00:00:00",
      })),
    );
    return {};
  },
  cases: [
    { endpoint: "GET /api/office-hours", paths: ["/api/office-hours"] },
    {
      endpoint: "GET /api/office-hours/host/$id/summary",
      paths: ({ ids }) =>
        [ids.member, ids.other, "none"].map(
          (host) => `/api/office-hours/host/${host}/summary`,
        ),
    },
    {
      endpoint: "GET /api/office-hours/bookings/$id/ics",
      paths: (world) =>
        [...BOOKINGS, "none"].map(
          (name) => `/api/office-hours/bookings/${id(world, name)}/ics`,
        ),
    },
    {
      endpoint: "DELETE /api/office-hours/bookings/$id",
      paths: (world) =>
        [...BOOKINGS, "none"].map(
          (name) => `/api/office-hours/bookings/${id(world, name)}`,
        ),
      before: async (world) => {
        const all = BOOKINGS.map((name) => id(world, name));
        await world.db.query(
          `update event set "canceledAt" = null where id = any($1) and id <> $2`,
          [all, id(world, "canceled")],
        );
        await world.db.query(
          `delete from notification where "entityType" = 'office-hours' and "entityId" = any($1)`,
          [all],
        );
      },
      rows: (world) => [
        {
          text: `select id, "canceledAt" is null as live, "slotKey" from event where id = any($1) order by id`,
          values: [BOOKINGS.map((name) => id(world, name))],
        },
        {
          text: `select "userId", "actorId", preview, link from notification where "entityType" = 'office-hours' and "entityId" = any($1) order by 1, 3`,
          values: [BOOKINGS.map((name) => id(world, name))],
        },
      ],
    },
  ],
};
