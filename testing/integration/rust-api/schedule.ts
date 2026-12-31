import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const at = (world: World, name: string) => `${world.ids.member}-e-${name}`;
const OLD = "2026-01-02T03:04:05.678Z";
/** A week that no other domain's events are in. */
const FROM = "from=2031-03-24T12:00:00Z";

async function reset(world: World) {
  const { db, ids } = world;
  await db.query(`delete from event where id like $1 or "createdById" = $2`, [
    `${ids.member}-e-%`,
    ids.admin,
  ]);
  await db.query("delete from tournament where id like $1", [
    `${ids.member}-e-%`,
  ]);
  const event = (name: string, more: Record<string, unknown>) => ({
    id: at(world, name),
    owner: "PLATFORM",
    kind: "premiere",
    title: `${name} "q" 🎬`,
    startsAt: "2031-03-26T18:00:00.000Z",
    visibility: "PUBLIC",
    createdAt: OLD,
    updatedAt: OLD,
    ...more,
  });
  await insert(db, "event", [
    event("once", { endsAt: "2031-03-26T19:30:30.000Z", href: "/x" }),
    event("daily", {
      kind: "daily-puzzle",
      startsAt: "2026-01-01T07:05:09.123Z",
      recurrence: "D",
      recurTz: "UTC",
      recurUntil: "2031-03-28T00:00:00.000Z",
    }),
    // Across the change of clocks, at a time that the change skips.
    event("weekly", {
      owner: "USER",
      kind: "event",
      hostId: ids.member,
      startsAt: "2031-03-16T01:30:00.000Z",
      recurrence: "W",
      recurTz: "Europe/Paris",
    }),
    event("monthly", {
      kind: "game-night",
      startsAt: "2030-01-25T20:00:00.000Z",
      endsAt: "2030-01-25T22:00:00.000Z",
      recurrence: "M",
      recurTz: "America/New_York",
    }),
    event("office", {
      owner: "USER",
      kind: "office-hours",
      hostId: ids.other,
      startsAt: "2031-03-27T10:00:00.000Z",
    }),
    event("odd", { recurrence: "X", startsAt: "2031-03-29T10:00:00.000Z" }),
    event("draft", { visibility: "DRAFT" }),
    event("off", { canceledAt: OLD }),
    event("late", { startsAt: "2031-03-31T00:00:00.000Z" }),
  ]);
  await insert(db, "event_occurrence_override", [
    {
      id: at(world, "skip"),
      eventId: at(world, "daily"),
      occurrenceAt: "2031-03-25T07:05:00.000Z",
      kind: "skip",
      createdAt: OLD,
      updatedAt: OLD,
    },
    {
      id: at(world, "move"),
      eventId: at(world, "daily"),
      occurrenceAt: "2031-03-27T07:05:00.000Z",
      kind: "move",
      startsAt: "2031-03-24T23:00:00.000Z",
      createdAt: OLD,
      updatedAt: OLD,
    },
  ]);
  await insert(db, "tournament", [
    {
      id: at(world, "cup"),
      name: "Cup",
      gameId: "g",
      createdById: ids.member,
      startsAt: "2031-03-26T18:00:00.000Z",
      createdAt: OLD,
      updatedAt: OLD,
    },
  ]);
}

const rows = ({ ids }: World) => [
  {
    text: `select owner, kind, title, href, "startsAt", "endsAt", recurrence, "recurTz", "recurUntil", visibility,
      "createdById", "updatedAt" > now() - interval '1 minute' as touched from event
      where id like $1 or "createdById" = $2 order by title, "startsAt", kind`,
    values: [`${ids.member}-e-%`, ids.admin],
  },
];
const write = (
  endpoint: string,
  bodies: Case["bodies"],
  more: Partial<Case> = {},
): Case => ({
  endpoint,
  paths: ["/api/schedule/admin"],
  bodies,
  before: reset,
  rows,
  ...more,
});
const slot = {
  kind: "season",
  title: " A slot ",
  href: " /here ",
  startsAt: "2031-04-01T10:00:00.000Z",
  durationMinutes: 45,
  recurrence: "weekly",
  until: "2031-05-01T10:00:00Z",
};

export const schedule: Domain = {
  name: "schedule",
  cases: [
    {
      endpoint: "GET /api/schedule",
      paths: [
        `/api/schedule?${FROM}`,
        `/api/schedule?${FROM}&days=31`,
        `/api/schedule?${FROM}&days=1`,
        "/api/schedule?from=2031-04-20T00:00:00Z&days=14",
        `/api/schedule?${FROM}&days=0`,
        `/api/schedule?${FROM}&days=32`,
        "/api/schedule?from=2031-02-30T00:00:00Z",
        "/api/schedule?from=2031-03-24",
      ],
      before: reset,
      fresh: true,
    },
    { endpoint: "GET /api/schedule/admin", paths: ["/api/schedule/admin"], before: reset },
    write(
      "POST /api/schedule/admin",
      [
        slot,
        { ...slot, recurrence: "once", durationMinutes: 0, href: null },
        { kind: "season", title: "t", startsAt: "2031-04-01T10:00:00Z" },
        { ...slot, kind: "other" },
        { ...slot, title: " " },
        { ...slot, startsAt: "2031-04-01" },
        { ...slot, durationMinutes: 1441 },
        {},
      ],
      // The new slot's id is made by each.
      { unstable: ["id"] },
    ),
    write("DELETE /api/schedule/admin", (world: World) => [
      { id: at(world, "once") },
      { id: at(world, "monthly") },
      { id: "nothing" },
      { id: "" },
      {},
    ]),
  ],
};
