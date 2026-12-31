import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-cv-${name}`;

/** A canvas that is over, one that is open and one to come. */
export const canvas: Domain = {
  name: "canvas",
  async seed(world) {
    const { db, ids } = world;
    const event = (name: string, from: number, to: number) => ({
      id: id(world, name),
      title: `Canvas "${name}" é`,
      width: 64,
      height: 64,
      cooldownSec: 3600,
      startsAt: ago(from),
      endsAt: ago(to),
      state: Buffer.alloc(64 * 64, name === "over" ? 3 : 0),
      createdById: ids.admin,
    });
    await put(world, "canvas_event", [
      event("over", 30, 20),
      event("older", 50, 40),
      event("open", 1, -30),
      event("next", -40, -50),
    ]);
    await put(world, "canvas_cooldown", [
      {
        eventId: id(world, "open"),
        userId: ids.admin,
        lastPlacedAt: new Date(),
      },
    ]);
    for (const [x, y, color] of [
      [0, 0, 1],
      [63, 63, 15],
      [5, 2, 3],
    ])
      await db.query(
        'insert into canvas_placement ("eventId", "userId", x, y, color) values ($1, $2, $3, $4, $5)',
        [id(world, "over"), ids.member, x, y, color],
      );
    return {};
  },
  cases: [
    { endpoint: "GET /api/canvas", paths: ["/api/canvas"] },
    {
      endpoint: "GET /api/canvas/state",
      paths: (world) => [
        ...["over", "open", "nothing"].map(
          (name) => `/api/canvas/state?id=${id(world, name)}`,
        ),
        "/api/canvas/state",
        "/api/canvas/state?id=",
        `/api/canvas/state?id=${"x".repeat(41)}`,
      ],
    },
    {
      endpoint: "GET /api/canvas/log",
      paths: (world) => {
        const over = `/api/canvas/log?id=${id(world, "over")}`;
        return [
          over,
          `${over}&after=0`,
          `${over}&after=`,
          `${over}&after=2147483000`,
          `${over}&after=-1`,
          `${over}&after=1.5`,
          `/api/canvas/log?id=${id(world, "open")}`,
          `/api/canvas/log?id=${id(world, "next")}`,
          "/api/canvas/log?id=nothing",
          "/api/canvas/log",
        ];
      },
    },
    {
      endpoint: "POST /api/canvas/place",
      // The end of a wait that begins now.
      unstable: ["nextAt"],
      atOnce: true,
      paths: ["/api/canvas/place"],
      bodies: (world) => {
        const at = (name: string, x: unknown, y: unknown, color: unknown) => ({
          eventId: id(world, name),
          x,
          y,
          color,
        });
        return [
          at("open", 3, 4, 5),
          at("open", 63, 63, 15),
          at("open", 64, 0, 0),
          at("open", 0, 255, 0),
          at("open", 0, 256, 0),
          at("open", -1, 0, 0),
          at("open", 0.5, 0, 0),
          at("open", 0, 0, 16),
          at("open", "1", 0, 0),
          at("over", 0, 0, 0),
          at("next", 0, 0, 0),
          at("nothing", 0, 0, 0),
          {},
        ];
      },
      async before(world) {
        const { db, ids } = world;
        const open = id(world, "open");
        await db.query(
          'delete from canvas_cooldown where "eventId" = $1 and "userId" <> $2',
          [open, ids.admin],
        );
        await db.query('delete from canvas_placement where "eventId" = $1', [
          open,
        ]);
        await db.query("update canvas_event set state = $2 where id = $1", [
          open,
          Buffer.alloc(64 * 64),
        ]);
      },
      rows: (world) => [
        {
          text: 'select "userId" from canvas_cooldown where "eventId" = $1 order by "userId"',
          values: [id(world, "open")],
        },
        {
          text: 'select "userId", x, y, color from canvas_placement where "eventId" = $1 order by id',
          values: [id(world, "open")],
        },
        {
          text: "select md5(state) from canvas_event where id = $1",
          values: [id(world, "open")],
        },
      ],
    },
  ],
};
