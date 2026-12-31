import type { Domain } from "./cases";
import { insert } from "./insert";

const STATUSES = [
  "OPEN",
  "ACCEPTED",
  "LIVE",
  "SETTLED",
  "DISPUTED",
  "CANCELLED",
  "EXPIRED",
] as const;

export const wagers: Domain = {
  name: "wagers",
  async seed({ db, ids }) {
    const { member, other, admin, banned } = ids;
    const at = (name: string) => `${member}-wager-${name}`;
    // None that has run out: a list is Node's while there is one.
    await db.query(
      `delete from wager_match where status = 'OPEN' and "expiresAt" <= now() + interval '1 day'`,
    );
    const players = [member, other, admin, banned];
    await insert(
      db,
      "wager_match",
      Array.from({ length: 42 }, (_, n) => {
        const status = STATUSES[n % STATUSES.length]!;
        const challenger = players[n % 4]!;
        const invited = n % 3 === 0 ? null : players[(n + 1) % 4]!;
        return {
          id: at(String(n).padStart(2, "0")),
          gameId: ["rmhtype", "slice-it", "gone-game"][n % 3],
          challengerId: challenger,
          opponentId: invited,
          stakeCoins: 5 + n,
          potCoins: 5 + n,
          status,
          winnerId: status === "SETTLED" ? challenger : null,
          resultSource: status === "SETTLED" ? "agreement" : null,
          challengerReportedWinnerId: n % 2 === 0 ? challenger : null,
          opponentReportedWinnerId: n % 5 === 0 ? challenger : null,
          expiresAt: "2099-01-01T00:00:00.5Z",
          // Two at one moment.
          createdAt: new Date(
            Date.UTC(2026, 0, 1, 0, Math.floor(n / 2), 0, 7),
          ).toISOString(),
          updatedAt: "2026-01-01",
        };
      }),
    );
    // Open to anybody, more of them than a page holds.
    await insert(
      db,
      "wager_match",
      Array.from({ length: 33 }, (_, n) => ({
        id: at(`open${String(n).padStart(2, "0")}`),
        gameId: n % 2 === 0 ? "rmhtype" : "void-breaker",
        challengerId: players[n % 4],
        stakeCoins: 10,
        potCoins: 10,
        status: "OPEN",
        expiresAt: "2099-01-01",
        createdAt: new Date(Date.UTC(2026, 1, 1, 0, n)).toISOString(),
        updatedAt: "2026-01-01",
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/wager",
      paths: [
        "",
        "?filter=open",
        "?filter=mine",
        "?filter=other",
        "?filter=mine&filter=open",
        "?game=rmhtype",
        "?game=void-breaker",
        "?game=",
        "?game=nothing",
        "?filter=mine&game=rmhtype",
      ].map((query) => `/api/wager${query}`),
    },
    {
      endpoint: "GET /api/wager/$id",
      paths: ({ ids }) =>
        ["00", "01", "02", "03", "05", "10", "17", "open00", "none"].map(
          (name) => `/api/wager/${ids.member}-wager-${name}`,
        ),
    },
  ],
};
