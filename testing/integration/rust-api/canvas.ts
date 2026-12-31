import type { Domain, World } from "./cases";
import { ago, put } from "./rows";

const at = (world: World, name: string) =>
  `${world.ids.member}-${name}`.slice(-40);

export const canvas: Domain = {
  name: "canvas",
  async seed(world) {
    const { member, other } = world.ids;
    const event = (name: string, startsAt: Date, endsAt: Date) => ({
      id: at(world, name),
      title: name,
      width: 4,
      height: 4,
      cooldownSec: 60,
      createdById: member,
      state: Buffer.from([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0, 1, 2, 3, 255]),
      startsAt,
      endsAt,
    });
    await put(world.db, "canvas_event", [
      event("cv-done", ago(9, "day"), ago(8, "day")),
      event("cv-live", ago(1, "day"), ago(-1, "day")),
      event("cv-next", ago(-1, "day"), ago(-2, "day")),
    ]);
    const { rows } = await world.db.query(
      `select count(*)::int as n from canvas_placement where "eventId" = $1`,
      [at(world, "cv-done")],
    );
    if (!rows[0].n)
      await put(
        world.db,
        "canvas_placement",
        [0, 1, 2, 3, 4].map((n) => ({
          eventId: at(world, "cv-done"),
          userId: n % 2 ? other : member,
          x: n % 4,
          y: n >> 2,
          color: n,
        })),
      );
    return { canvas: member };
  },
  cases: [
    {
      endpoint: "GET /api/canvas/state",
      paths: (world) => [
        ...["cv-done", "cv-live", "nothing"].map(
          (n) => `/api/canvas/state?id=${at(world, n)}`,
        ),
        "/api/canvas/state",
        "/api/canvas/state?id=",
        `/api/canvas/state?id=${"x".repeat(41)}`,
      ],
    },
    {
      endpoint: "GET /api/canvas/log",
      paths: (world) => [
        ...["cv-done", "cv-live", "cv-next", "nothing"].map(
          (n) => `/api/canvas/log?id=${at(world, n)}`,
        ),
        `/api/canvas/log?id=${at(world, "cv-done")}&after=`,
        `/api/canvas/log?id=${at(world, "cv-done")}&after=999999999999`,
        `/api/canvas/log?id=${at(world, "cv-done")}&after=-1`,
        `/api/canvas/log?id=${at(world, "cv-done")}&after=x`,
        "/api/canvas/log",
      ],
    },
  ],
};
