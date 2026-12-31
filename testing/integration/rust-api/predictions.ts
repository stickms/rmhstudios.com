import type { Domain } from "./cases";
import { insert } from "./insert";

export const predictions: Domain = {
  name: "predictions",
  async seed({ db, ids }) {
    const { member, other, admin, banned } = ids;
    const at = (name: string | number) => `${member}-market-${name}`;
    const names = [
      ["open", "OPEN", other],
      ["done", "RESOLVED_YES", other],
      ["waiting", "PENDING", member],
      ["refused", "DENIED", other],
      ["orphan", "PENDING", null],
      ["quiet", "OPEN", other],
    ] as const;
    await insert(
      db,
      "prediction",
      names.map(([name, status, creatorId]) => ({
        id: at(name),
        title: `Will ${name}?`,
        status,
        creatorId,
        updatedAt: "2026-01-01",
      })),
    );
    // By everybody: `banned` is banned and has blocked `member`, and `admin` muted `other` until yesterday.
    const past = at("was-banned");
    await insert(db, "user", [
      {
        id: past,
        name: null,
        email: `${past}@example.test`,
        updatedAt: "2026-01-01",
        bannedUntil: "2026-01-01",
      },
    ]);
    await db.query(
      `insert into user_mute (id, "muterId", "mutedId") values ($1, $2, $3) on conflict do nothing`,
      [at("mute"), other, admin],
    );
    const authors = [member, other, admin, banned, past];
    await insert(
      db,
      "prediction_comment",
      names.flatMap(([name], market) =>
        name === "quiet"
          ? []
          : Array.from({ length: market === 0 ? 70 : 3 }, (_, n) => ({
              id: at(`${name}-comment${String(n).padStart(2, "0")}`),
              predictionId: at(name),
              userId: authors[n % authors.length],
              body: `I say "${n}" <b> 👍`,
              side: [null, "YES", "NO"][n % 3],
              shares: n,
              // Four at one moment.
              createdAt: new Date(
                Date.UTC(2026, 0, 1, 0, Math.floor(n / 4), 0, 123),
              ).toISOString(),
            })),
      ),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/predictions/$id/comments",
      paths: ({ ids }) => {
        const at = (name: string) => `${ids.member}-market-${name}`;
        const minute = (n: number) => Date.UTC(2026, 0, 1, 0, n, 0, 123);
        const open = `/api/predictions/${at("open")}/comments`;
        return [
          open,
          `${open}?cursor=${minute(12)}.${at("open-comment50")}`.slice(0, 400),
          `${open}?cursor=${minute(12)}.${at("open-comment48")}`,
          `${open}?cursor=${minute(3)}.zzz`,
          `${open}?cursor=${minute(3)}.!`,
          `${open}?cursor=0.x`,
          `${open}?cursor=-0.x`,
          `${open}?cursor=1e15.x`,
          `${open}?cursor=0x19b7f8f0000.x`,
          `${open}?cursor=8640000000000000.x`,
          `${open}?cursor=8640000000000001.x`,
          `${open}?cursor=253402300800000.x`,
          `${open}?cursor=x.y`,
          `${open}?cursor=.y`,
          `${open}?cursor=5.`,
          `${open}?cursor=`,
          `${open}?cursor=a&cursor=0.x`,
          `${open}?cursor=${"9".repeat(80)}`,
          `${open}?cursor=${"9".repeat(81)}`,
          ...["done", "waiting", "refused", "orphan", "quiet", "none"].map(
            (name) => `/api/predictions/${at(name)}/comments`,
          ),
        ];
      },
    },
  ],
};
