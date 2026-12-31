import type { Domain } from "./cases";
import { insert } from "./insert";

export const forecasting: Domain = {
  name: "forecasting",
  async seed({ db, ids }) {
    const { member, other, admin, banned } = ids;
    const at = (name: string | number) => `${member}-fc-${name}`;
    const people = [member, other, admin, banned];
    await insert(
      db,
      "prediction",
      Array.from({ length: 28 }, (_, n) => ({
        id: at(n),
        title: `Forecast ${n}`,
        status: n === 27 ? "OPEN" : n % 3 === 0 ? "RESOLVED_NO" : "RESOLVED_YES",
        updatedAt: "2026-01-01",
      })),
    );
    // `member` has enough for a profile, `other` a few, `banned` one that says nothing.
    await insert(
      db,
      "prediction_position",
      people.flatMap((user, who) =>
        Array.from({ length: [28, 6, 4, 1][who]! }, (_, n) => ({
          id: at(`p${who}-${String(n).padStart(2, "0")}`),
          predictionId: at(n),
          userId: user,
          yesShares: who === 3 ? 10 : n % 2 === 0 ? 40.5 : 0.25,
          noShares: who === 3 ? 10 : n % 2 === 0 ? 0 : 33.3,
          spent: 17 + n,
          // Some from before the column: told from what was paid.
          lastP:
            who === 3
              ? null
              : n % 5 === 4
                ? null
                : ((n * 7 + who * 13) % 101) / 100,
          updatedAt: new Date(Date.UTC(2026, 0, 1, 0, n)).toISOString(),
        })),
      ),
    );
    // Ends far in the future, so that these are the newest whatever else there is.
    for (const [name, end, markets] of [
      ["full", "2099-06-01", Array.from({ length: 28 }, (_, n) => n)],
      ["open", "2099-05-01", [27]],
      ["empty", "2099-04-01", []],
    ] as const) {
      await insert(db, "prediction_season", [
        {
          id: at(name).slice(0, 40),
          title: `Season "${name}"`,
          startsAt: "2026-01-01T00:00:00.5Z",
          endsAt: end,
        },
      ]);
      await insert(
        db,
        "prediction_season_market",
        markets.map((n) => ({
          seasonId: at(name).slice(0, 40),
          predictionId: at(n),
        })),
      );
    }
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/forecasting/seasons",
      paths: ({ ids }) => [
        "/api/forecasting/seasons",
        ...["full", "open", "empty", "none"].map(
          (name) =>
            `/api/forecasting/seasons?id=${`${ids.member}-fc-${name}`.slice(0, 40)}`,
        ),
        "/api/forecasting/seasons?id=",
        `/api/forecasting/seasons?id=${"x".repeat(41)}`,
      ],
    },
    {
      endpoint: "GET /api/forecasting/calibration",
      paths: ["/api/forecasting/calibration"],
    },
  ],
};
