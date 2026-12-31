import type { Domain } from "./cases";
import { insert } from "./insert";

const DAY = 86_400_000;
const FIRST = Date.UTC(2025, 11, 31);
/** The moment of the `n`th row from the newest. */
const at = (n: number) => FIRST - n * DAY;

export const kaikai: Domain = {
  name: "kaikai",
  async seed({ db, ids }) {
    const { member, other, admin, banned } = ids;
    const people = [member, other, admin, banned];
    // Only these, so that both servers count the same: enough that the pages asked for are far from the end.
    await db.query("delete from kaikai_debt_entry");
    const categories = ["food", "transit", "rent", "gear", "gambling", "new-one"];
    await insert(
      db,
      "kaikai_debt_entry",
      Array.from({ length: 420 }, (_, n) => ({
        id: `${member}-debt-${String(n).padStart(3, "0")}`,
        source: n % 4 === 0 ? "member" : n % 97 === 0 ? "other" : "ledger",
        item: `Item "${n}" 👍`,
        note: `<note ${n}>`,
        category: categories[n % categories.length],
        amountCents: n === 5 ? 20_000_000 : 1 + ((n * 7919) % 30_011),
        claim: n % 4 === 0 ? "I paid" : null,
        addedById: n % 4 === 0 ? people[(n / 4) % 4] : null,
        creditorId: n % 4 === 0 || n % 3 === 0 ? null : people[n % 3],
        createdAt: new Date(at(n) + (n % 24) * 3_600_000 + 7).toISOString(),
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/kaikai-debt",
      paths: ["/api/kaikai-debt"],
      // The clock of the answer.
      unstable: ["asOfMs"],
    },
    {
      endpoint: "GET /api/kaikai-debt/ledger",
      paths: [
        "",
        `?cursor=${at(3)}`,
        `?cursor=${at(150)}`,
        `?cursor=${at(3)}&cursor=${at(30)}`,
        "?cursor=999999999999999",
        "?cursor=253402300800000",
        "?cursor=1",
        "?cursor=0",
        "?cursor=",
        "?cursor=-1",
        "?cursor=1.5",
        "?cursor=1234567890123456",
        "?cursor=x",
      ].map((query) => `/api/kaikai-debt/ledger${query}`),
    },
    {
      endpoint: "GET /api/kaikai-debt/stats",
      paths: ["/api/kaikai-debt/stats"],
      unstable: ["asOfMs"],
    },
  ],
};
