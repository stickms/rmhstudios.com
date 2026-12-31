import type { Domain, World } from "./cases";
import { club, clubId, clubSlug } from "./club";
import { insert } from "./insert";

const id = (world: World, name: string) => clubId(world, `along-${name}`);
/** In the open club one of each status. `shut` is in the private one. `timed`'s club has timed `other` out. */
const ALONGS = [
  ["active", "along"],
  ["paused", "along"],
  ["done", "along"],
  ["cancelled", "along"],
  ["shut", "alongshut"],
  ["timed", "alongtimed"],
] as const;

async function reset(world: World) {
  const { db, ids } = world;
  const alongs = ALONGS.map(([name]) => id(world, name));
  await db.query(`delete from read_along where id = any($1)`, [alongs]);
  await insert(
    db,
    "read_along",
    ALONGS.map(([name, of], i) => ({
      id: id(world, name),
      communityId: clubId(world, of),
      createdById: ids.member,
      docSlug: "a-book",
      bookTitle: `Book ${name}`,
      weekday: 1,
      minuteOfDay: 545,
      timeZone: "UTC",
      status: name === "shut" || name === "timed" ? "active" : name,
      pausedReason: name === "paused" ? "manual" : null,
      createdAt: `2026-01-0${i + 1}T00:00:00`,
    })),
  );
  await insert(
    db,
    "read_along_part",
    ALONGS.flatMap(([name]) =>
      [1, 2].map((position) => ({
        id: id(world, `${name}-${position}`),
        readAlongId: id(world, name),
        position,
        label: `Part ${position}`,
        startPage: position * 10,
        endPage: position * 10 + 9,
        opensAt: `209${position}-01-01T09:05:00`,
        postedAt:
          position === 1 && name !== "paused" ? "2026-01-01T09:05:00" : null,
      })),
    ),
  );
  await insert(
    db,
    "read_along_reader",
    [ids.admin, ids.banned, ids.member].map((userId, i) => ({
      readAlongId: id(world, "active"),
      userId,
      notify: i !== 2,
      joinedAt: `2026-01-01T00:0${i}:00`,
    })),
  );
}

const rows = (world: World) => [
  {
    text: `select "readAlongId", "userId", notify, "lastPartDone" from read_along_reader
      where "readAlongId" = any($1) order by 1, 2`,
    values: [ALONGS.map(([name]) => id(world, name))],
  },
];

const of = (name: string) =>
  ALONGS.find(([known]) => known === name)?.[1] ?? "along";
const base = (world: World, name: string) =>
  `/api/communities/${clubSlug(world, of(name))}/read-alongs/${id(world, name)}`;
const paths = (suffix: string) => (world: World) =>
  [...ALONGS.map(([name]) => name), "none"].map(
    (name) => base(world, name) + suffix,
  );

export const readAlongs: Domain = {
  name: "read-alongs",
  async seed(world) {
    await club(world, "along");
    await club(world, "alongtimed");
    const { db, ids } = world;
    await insert(db, "community_ban", [
      {
        id: id(world, "timeout"),
        communityId: clubId(world, "alongtimed"),
        userId: ids.other,
        kind: "timeout",
        endsAt: "2098-09-03T04:05:06",
      },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/communities/$slug/read-alongs",
      paths: (world) =>
        ["along", "alongshut", "alongtimed", "none"].map(
          (name) => `/api/communities/${clubSlug(world, name)}/read-alongs`,
        ),
    },
    {
      endpoint: "GET /api/communities/$slug/read-alongs/$id",
      paths: paths(""),
    },
    {
      endpoint: "POST /api/communities/$slug/read-alongs/$id/join",
      paths: paths("/join"),
      bodies: ["", "{", { notify: false }, {}, { notify: 1 }, { more: true }],
      before: reset,
      rows,
      atOnce: true,
    },
    {
      endpoint: "DELETE /api/communities/$slug/read-alongs/$id/join",
      paths: paths("/join"),
      before: reset,
      rows,
    },
    {
      endpoint: "PUT /api/communities/$slug/read-alongs/$id/progress",
      paths: paths("/progress"),
      bodies: [{ part: 1 }, { part: 0 }, { part: 2 }, { part: 21 }, {}],
      before: reset,
      rows,
    },
  ],
};
