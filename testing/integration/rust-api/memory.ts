import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

async function put(world: World) {
  const { db, ids } = world;
  await db.query(`delete from member_memory where "userId" = any($1)`, [
    Object.values(ids),
  ]);
  const row = (userId: string, key: string, n: number, more: object = {}) => ({
    id: `${userId}-${key}`,
    userId,
    key,
    value: `v "${key}" é 🐈`,
    source: "coach",
    updatedAt: `2026-01-0${n}T12:00:00.000`,
    createdAt: "2026-01-01T12:00:00.000",
    ...more,
  });
  await insert(db, "member_memory", [
    row(ids.member, "prefers.tone", 1),
    row(ids.member, "goal.old", 2, { expiresAt: "2026-02-01T00:00:00.000" }),
    row(ids.member, "goal.new", 3, { expiresAt: "2099-01-01T00:00:00.000" }),
    row(ids.member, "context.x", 4, {
      source: "member",
      confirmedAt: "2026-01-04T12:00:00.000",
    }),
    row(ids.other, "prefers.tone", 1),
  ]);
}

const rows = ({ ids }: World) => [
  {
    text: `select "userId", key, value, source, "confirmedAt" is null as unconfirmed, "expiresAt" is null as kept from member_memory where "userId" = any($1) order by "userId", key`,
    values: [Object.values(ids)],
  },
];

const write = (endpoint: string, bodies: unknown[]): Case => ({
  endpoint,
  paths: ["/api/memory"],
  before: put,
  bodies,
  rows,
});

export const memory: Domain = {
  name: "memory",
  cases: [
    { endpoint: "GET /api/memory", paths: ["/api/memory"], before: put },
    write("POST /api/memory", [
      { key: "prefers.tone", value: "  plain  " },
      { key: "goal.a-b.c2", value: "x" },
      { key: "prefers", value: "x" },
      { key: "prefers.", value: "x" },
      { key: "other.thing", value: "x" },
      { key: "Prefers.tone", value: "x" },
      { key: "", value: "x" },
      { key: "prefers.a", value: "  " },
      { key: "prefers.a", value: "y".repeat(401) },
      { key: "prefers.a", value: "🐈".repeat(200) },
      { key: `prefers.${"a".repeat(57)}`, value: "x" },
      { key: 1, value: "x" },
      {},
    ]),
    write("DELETE /api/memory", [
      { key: "prefers.tone" },
      { key: "nothing.here" },
      { key: "" },
      {},
      undefined,
      { key: 1 },
      { key: null },
      { key: "a".repeat(65) },
    ]),
  ],
};
