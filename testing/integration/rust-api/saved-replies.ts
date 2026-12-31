import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const at = ({ ids }: World, name: string) => `${ids.member}-reply-${name}`;

/** The member's three, two at one place, and one of somebody else's: as they were before each request. */
async function put(world: World) {
  const { db, ids } = world;
  await db.query(`delete from saved_reply where "userId" = any($1)`, [
    Object.values(ids),
  ]);
  const reply = (name: string, userId: string, position: number) => ({
    id: at(world, name),
    userId,
    title: `t "${name}" é 🐈`,
    body: "b <&>",
    position,
    createdAt: `2026-01-0${position + 1}T12:00:00.000`,
    updatedAt: "2026-01-01T12:00:00.000",
  });
  await insert(db, "saved_reply", [
    reply("one", ids.member, 0),
    reply("two", ids.member, 1),
    reply("three", ids.member, 2),
    reply("theirs", ids.other, 0),
  ]);
}

const rows = ({ ids }: World) => [
  {
    text: `select title, body, position, "useCount", "lastUsedAt" is null as unused from saved_reply where "userId" = any($1) order by "userId", position, "createdAt"`,
    values: [Object.values(ids)],
  },
];

const write = (
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
): Case => ({
  endpoint,
  paths,
  bodies,
  before: put,
  rows,
  // A new row's id, and when a reply was just used.
  unstable: endpoint.startsWith("POST /api/saved-replies") ? ["id"] : [],
});

const own = (world: World) =>
  ["one", "theirs", "none"].map(
    (name) => `/api/saved-replies/${at(world, name)}`,
  );

export const savedReplies: Domain = {
  name: "saved-replies",
  async seed(world) {
    await put(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/saved-replies",
      paths: ["/api/saved-replies"],
      before: put,
    },
    write(
      "POST /api/saved-replies",
      ["/api/saved-replies"],
      [
        { title: " a ", body: " b " },
        { title: "", body: "b" },
        { title: "x".repeat(61), body: "b" },
        { title: "x".repeat(60), body: "y".repeat(2001) },
        { title: 1, body: "b" },
        {},
      ],
    ),
    // With all 50 taken.
    {
      ...write(
        "POST /api/saved-replies",
        ["/api/saved-replies"],
        [{ title: "a", body: "b" }],
      ),
      before: async (world) => {
        await put(world);
        await world.db.query(
          `insert into saved_reply (id, "userId", title, body, position, "updatedAt")
           select $1::text || n, $2, 't', 'b', 3 + n, now() from generate_series(1, 47) n`,
          [at(world, "full"), world.ids.member],
        );
      },
      readers: ["member"],
    },
    write("PATCH /api/saved-replies/$id", own, [
      { title: " new " },
      { body: "new" },
      { title: "a", body: "b" },
      { title: " " },
      { body: null },
      {},
    ]),
    write("DELETE /api/saved-replies/$id", own),
    write("POST /api/saved-replies/$id/use", (world) =>
      own(world).map((path) => `${path}/use`),
    ),
    write(
      "PUT /api/saved-replies/order",
      ["/api/saved-replies/order"],
      (world) => [
        { ids: `${at(world, "three")},${at(world, "one")}` },
        { ids: at(world, "two") },
        { ids: `${at(world, "one")},${at(world, "one")}` },
        { ids: `${at(world, "one")},${at(world, "theirs")}` },
        { ids: "nobody" },
        { ids: "" },
        { ids: "a,".repeat(60) },
        { ids: 1 },
        {},
      ],
    ),
  ],
};
