import type { Domain } from "./cases";
import { insert } from "./insert";

export const creator: Domain = {
  name: "creator",
  async seed({ db, ids }) {
    const { member, other, admin, banned } = ids;
    const at = (name: string | number) => `${member}-creator-${name}`;
    const now = new Date();
    // The middle of the month so many months ago.
    const months = (n: number) =>
      new Date(
        Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - n, 1, 0, 0, 0),
      );
    const coins = (n: number, more: Record<string, unknown>) => ({
      id: at(`tx${n}`),
      senderId: other,
      recipientId: member,
      amount: 100 + n,
      type: "TIP",
      createdAt: months(1).toISOString(),
      note: n % 2 ? null : 'Thänks "you" 👍',
      ...more,
    });
    await insert(
      db,
      "coin_transaction",
      [
        // Six at one moment, one by nobody, one by a member who is shown under another name.
        {},
        {},
        {},
        {},
        {},
        { senderId: null },
        { createdAt: months(0).toISOString() },
        { createdAt: months(-1).toISOString(), senderId: admin },
        { createdAt: months(5).toISOString() },
        { createdAt: new Date(months(5).getTime() - 1).toISOString() },
        { type: "MEMBERSHIP" },
        { type: "MEMBERSHIP", createdAt: months(3).toISOString() },
        { type: "PURCHASE", entityType: "storefront" },
        { type: "PURCHASE", entityType: "rmhark" },
        {
          type: "PURCHASE",
          entityType: "build",
          createdAt: months(9).toISOString(),
        },
        { type: "PURCHASE", entityType: "shop" },
        { type: "PURCHASE" },
        { type: "REWARD" },
        { senderId: member, recipientId: other },
        { senderId: member, recipientId: admin, amount: 3 },
      ].map((more, n) => coins(n, more)),
    );
    await insert(
      db,
      "redemption_request",
      [
        ...Array.from({ length: 31 }, (_, n) => ({
          userId: member,
          amountCoins: 1 + n,
          status: ["PENDING", "APPROVED", "FULFILLED", "REJECTED"][n % 4],
        })),
        // More than was earned.
        { userId: admin, amountCoins: 5000, status: "PENDING" },
        { userId: banned, amountCoins: 7, status: "REJECTED" },
      ].map((more, n) => ({
        id: at(`redeem${n}`),
        kind: n % 3 ? "SUB_CREDIT" : "PAYOUT",
        createdAt: new Date(
          Date.UTC(2026, 0, 1 + Math.floor(n / 2)),
        ).toISOString(),
        ...(n % 3
          ? { tierGranted: "pro", monthsGranted: n }
          : {
              fiatValueCents: n * 10,
              note: "Bänk",
              reviewedById: admin,
              reviewNote: "ok",
              externalRef: "x1",
              reviewedAt: "2026-02-01T00:00:00.123",
              fulfilledAt: "2026-02-02T00:00:00",
            }),
        ...more,
      })),
    );
    await insert(
      db,
      "creator_tier",
      [
        { sortOrder: 2, perks: ["badge", "chat", "badge", "gone", 5] },
        { sortOrder: 1, perks: "badge" },
        { sortOrder: 0, active: false },
        { sortOrder: 3, perks: ["early_builds", "posts"] },
        { sortOrder: 1, creatorId: other },
      ].map((more, n) => ({
        id: at(`tier${n}`),
        creatorId: member,
        name: `Tiér ${n}`,
        priceCoins: 100 * n,
        ...more,
      })),
    );
    await insert(
      db,
      "creator_membership",
      [
        [other, "2099-01-01"],
        [admin, "2099-01-01"],
        [banned, "2020-01-01"],
      ].map(([supporterId, expiresAt]) => ({
        id: at(`of-${supporterId}`),
        creatorId: member,
        supporterId,
        priceCoins: 1,
        expiresAt,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/creator/studio-overview",
      paths: ["/api/creator/studio-overview"],
    },
    { endpoint: "GET /api/creator/redeem", paths: ["/api/creator/redeem"] },
  ],
};
