import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-sp-${name}`;

/** `member` hosts the spaces that are started and ended. */
async function reset(world: World) {
  const { db } = world;
  await db.query(
    `update group_call set status = 'SCHEDULED', "startedAt" = null, "endedAt" = null where id = $1`,
    [id(world, "planned")],
  );
  await db.query(
    `update group_call set status = 'ACTIVE', "endedAt" = null where id = $1`,
    [id(world, "open")],
  );
}

const rows = (world: World) => [
  {
    text: `select id, status::text, "startedAt" is null as unstarted, "endedAt" is null as unended from group_call where id like $1 order by id`,
    values: [`${id(world, "")}%`],
  },
];

const paths = (end: string) => (world: World) =>
  ["planned", "open", "over", "call", "nothing"].map(
    (name) => `/api/spaces/${id(world, name)}${end}`,
  );

export const spaces: Domain = {
  name: "spaces",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [{ id: at("host"), name: "Host é" }]);
    await put(db, "community", [
      {
        id: at("closed"),
        slug: at("closed").toLowerCase(),
        name: "Closed",
        isPrivate: true,
        createdById: ids.admin,
      },
    ]);
    await put(db, "community_member", [
      { id: at("cm"), communityId: at("closed"), userId: ids.other },
    ]);
    const call = (
      name: string,
      hostId: string,
      status: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      hostId,
      origin: "PROFILE",
      status,
      title: `Space "${name}"`,
      createdAt: ago(1, "day"),
      startedAt: status === "SCHEDULED" ? null : ago(2, "hour"),
      endedAt: status === "ENDED" ? ago(1, "hour") : null,
      ...more,
    });
    await put(db, "group_call", [
      call("planned", ids.member, "SCHEDULED", {
        pinned: JSON.stringify({ kind: "url", ref: "https://a.example", x: 1 }),
      }),
      call("open", ids.member, "ACTIVE"),
      call("over", at("host"), "ENDED"),
      call("call", at("host"), "ACTIVE", { title: null }),
      call("hidden", at("host"), "ENDED", {
        communityId: at("closed"),
        origin: "COMMUNITY",
      }),
    ]);
    await put(db, "group_call_message", [
      {
        id: at("m1"),
        callId: at("over"),
        userId: ids.other,
        body: 'said "é"',
        createdAt: ago(90, "minute"),
      },
      {
        id: at("m2"),
        callId: at("over"),
        userId: at("host"),
        body: "and again",
        createdAt: ago(80, "minute"),
      },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/spaces",
      paths: ["/api/spaces?live=1", "/api/spaces", "/api/spaces?live=0"],
      before: reset,
    },
    {
      endpoint: "GET /api/spaces/live",
      paths: ["/api/spaces/live"],
      before: reset,
    },
    {
      endpoint: "GET /api/spaces/$id",
      paths: (world) => [
        ...paths("")(world),
        `/api/spaces/${id(world, "hidden")}`,
      ],
      before: reset,
    },
    {
      endpoint: "POST /api/spaces/$id/start",
      paths: paths("/start"),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/spaces/$id/end",
      paths: paths("/end"),
      before: reset,
      rows,
    },
  ],
};
