import type { Domain } from "./cases";
import { ago, put } from "./put";

export const activity: Domain = {
  name: "activity",
  async seed(world) {
    const { member, other } = world.ids;
    const { rows } = await world.db.query(
      `select 1 from activity where "userId" = $1 limit 1`,
      [member],
    );
    if (rows.length) return {};
    const row = (n: number, more: Record<string, unknown> = {}) => ({
      userId: member,
      verb: n % 2 ? "VIEWED" : "PLAYED",
      kind: n % 3 ? "game" : "doc",
      entityId: `e${n % 4}`,
      meta: JSON.stringify(n % 5 ? { n, at: 'é "q"' } : null),
      at: ago(1, n),
      ...more,
    });
    await put(world, "activity", [
      ...Array.from({ length: 27 }, (_, n) => row(n)),
      row(99, { userId: other }),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/activity",
      paths: [
        "",
        "limit=50",
        "limit=1",
        "kind=doc",
        "entityId=e1&kind=game",
        "kind=",
        "kind=nothing",
        "limit=0",
        "limit=51",
        "limit=x",
        `kind=${"x".repeat(25)}`,
        `entityId=${"x".repeat(192)}`,
      ].map((query) => `/api/activity?${query}`),
    },
  ],
};
