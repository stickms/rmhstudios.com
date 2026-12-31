import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-wn-${name}`;

const poll = (
  world: World,
  name: string,
  creatorId: string,
  more: Record<string, unknown> = {},
) => ({
  id: id(world, name),
  creatorId,
  title: `Poll "${name}" é`,
  tz: "Europe/Helsinki",
  firstDay: "2026-05-30",
  days: 3,
  dayStartHour: 9,
  dayEndHour: 17,
  slotMin: 60,
  createdAt: ago(2, "day"),
  ...more,
});

async function reset(world: World) {
  const { db, ids } = world;
  await put(db, "availability_poll", [poll(world, "gone", ids.member)]);
}

export const when: Domain = {
  name: "when",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [
      { id: at("host"), name: "Host é", handle: `${at("host")}h` },
      { id: at("late"), name: "Late" },
    ]);
    await put(db, "availability_poll", [
      poll(world, "mine", ids.member),
      poll(world, "invited", at("host"), {
        description: "Come",
        createdAt: ago(1, "day"),
      }),
      poll(world, "answered", at("host"), {
        firstDay: "2026-02-31",
        lockedStartMin: 29_000_000,
        lockedEndMin: 29_000_060,
        lockedAt: ago(1, "hour"),
      }),
      poll(world, "stranger", at("host")),
    ]);
    await put(db, "availability_poll_invitee", [
      { id: at("i1"), pollId: at("invited"), userId: ids.member },
      { id: at("i2"), pollId: at("invited"), userId: at("late") },
      { id: at("i3"), pollId: at("mine"), userId: ids.other },
      { id: at("i4"), pollId: at("mine"), userId: at("late") },
    ]);
    const response = (name: string, pollId: string, userId: string) => ({
      id: at(name),
      pollId: at(pollId),
      userId,
      answers: "0120",
      createdAt: ago(3, "hour"),
      updatedAt: ago(2, "hour"),
    });
    await put(db, "availability_poll_response", [
      response("r1", "answered", ids.member),
      response("r2", "mine", ids.other),
      response("r3", "mine", ids.member),
    ]);
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/when", paths: ["/api/when"], before: reset },
    {
      endpoint: "GET /api/when/$id",
      paths: (world) =>
        ["mine", "invited", "answered", "stranger", "nothing"].map(
          (name) => `/api/when/${id(world, name)}`,
        ),
      before: reset,
    },
    {
      endpoint: "DELETE /api/when/$id",
      paths: (world) =>
        ["gone", "stranger", "nothing"].map(
          (name) => `/api/when/${id(world, name)}`,
        ),
      before: reset,
      rows: (world) => [
        {
          text: "select id from availability_poll where id like $1 order by id",
          values: [`${id(world, "")}%`],
        },
      ],
    },
    {
      endpoint: "GET /api/when/$id/ics",
      paths: (world) =>
        ["mine", "invited", "answered", "stranger", "nothing"].map(
          (name) => `/api/when/${id(world, name)}/ics`,
        ),
    },
  ],
};
