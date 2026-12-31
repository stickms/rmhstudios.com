import type { Domain } from "./cases";
import { insert } from "./insert";

export const globeset: Domain = {
  name: "globeset",
  async seed({ db, ids }) {
    const at = "2026-01-01";
    await insert(db, "globeset_player", [
      { id: `${ids.member}-gs`, userId: ids.member, racesPlayed: 7, racesWon: 2, bestRaceMs: 41234, setsFound: 33, updatedAt: at },
      { id: `${ids.other}-gs`, userId: ids.other, racesPlayed: 1, racesWon: 0, setsFound: 0, updatedAt: at },
    ]);
    return {};
  },
  cases: [{ endpoint: "GET /api/globeset/record", paths: ["/api/globeset/record", "/api/globeset/record?x=1"] }],
};
