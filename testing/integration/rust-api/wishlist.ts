import type { Domain } from "./cases";
import { ago, put } from "./put";

export const wishlist: Domain = {
  name: "wishlist",
  async seed(world) {
    const { member, other, admin } = world.ids;
    const wish = (
      n: number,
      entityType: string,
      entityId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: `${member}-wl${n}`,
      userId: member,
      entityType,
      entityId,
      createdAt: ago(n),
      ...more,
    });
    await put(world, "wishlist_entry", [
      wish(1, "shop_item", "badge.star", { targetPrice: 5 }),
      wish(2, "shop_item", "nothing"),
      wish(3, "market_cosmetic", "color.ocean"),
      wish(4, "creator_builds", other),
      wish(5, "creator_builds", "nobody"),
      wish(6, "something", 'é "x"'),
      wish(7, "shop_item", "badge.star", { userId: admin }),
    ]);
    await world.db.query(
      `update user_profile set "wishlistPublic" = false where "userId" = $1`,
      [admin],
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/users/$id/wishlist",
      fresh: true,
      paths: ({ ids }) =>
        [ids.member, ids.other, ids.admin, "nobody-at-all"].map(
          (id) => `/api/users/${id}/wishlist`,
        ),
    },
  ],
};
