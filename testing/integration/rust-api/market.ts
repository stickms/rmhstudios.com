import type { Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) => `${ids.member}-${name}`;

export const market: Domain = {
  name: "market",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const at = (name: string | number) => id(world, name);
    const day = (n: number) => new Date(Date.UTC(2027, 0, n)).toISOString();
    const sellers = [member, other, admin, banned];

    // Every state, by everybody, two at one price and moment. One item has a price that is no whole number in the middle.
    const cosmetic = (n: number, more: Record<string, unknown>) => ({
      id: at(`cos${n}`),
      kind: "COSMETIC",
      sellerId: sellers[n % 4],
      inventoryId: at(`inv${n}`),
      itemId: "color.ocean",
      priceCoins: 10 + Math.floor(n / 2),
      createdAt: day(1 + Math.floor(n / 3)),
      updatedAt: day(1),
      ...more,
    });
    await insert(
      db,
      "listing",
      Array.from({ length: 24 }, (_, n) =>
        cosmetic(n, {
          status: ["ACTIVE", "HELD", "SOLD", "CANCELED", "ACTIVE", "HELD"][
            n % 6
          ],
          itemId: n > 19 ? "badge.star" : n > 16 ? "gone.item" : "color.ocean",
        }),
      ),
    );
    await insert(
      db,
      "listing",
      Array.from({ length: 34 }, (_, n) =>
        cosmetic(100 + n, {
          status: "SOLD",
          itemId: at("many").slice(-60),
          priceCoins: (n * 37) % 101,
          closedAt: n < 2 ? null : day(Math.floor(n / 2)),
        }),
      ),
    );
    await insert(
      db,
      "listing",
      [3, 8, 5, 5].map((priceCoins, n) =>
        cosmetic(200 + n, {
          status: "SOLD",
          itemId: at("four").slice(-60),
          priceCoins,
          closedAt: day(n),
        }),
      ),
    );
    await insert(db, "listing", [
      cosmetic(300, {
        status: "SOLD",
        itemId: at("one").slice(-60),
        closedAt: day(0),
      }),
    ]);

    const card = (n: number, more: Record<string, unknown>) => ({
      id: at(`card${n}`),
      kind: "CARD",
      status: "ACTIVE",
      sellerId: other,
      gameId: "rmhbox",
      cardIndex: 0,
      priceCoins: 1 + Math.floor(n / 2),
      createdAt: day(1),
      updatedAt: day(1),
      ...more,
    });
    await insert(
      db,
      "listing",
      [
        {},
        { sellerId: member },
        { foil: true },
        { cardIndex: 7 },
        { cardIndex: 5 },
        { cardIndex: -1 },
        { gameId: "hearthworks" },
        { gameId: "hearthworks", cardIndex: 2 },
        { gameId: "gone" },
        { status: "SOLD", cardIndex: 3 },
        { status: "HELD", cardIndex: 3 },
        { sellerId: admin },
        { sellerId: admin, foil: true },
        { sellerId: member, cardIndex: 4 },
      ].map((more, n) => card(n, more)),
    );

    // `other` sells all sorts, a member who is leaving sells too, and what is for sale alone goes past a page.
    const leaving = at("leaving");
    const named = at("shop").slice(-24);
    await insert(db, "user", [
      {
        id: leaving,
        name: "Leaving",
        email: `${leaving}@example.test`,
        handle: at("leaves").slice(-24),
        deletionScheduledAt: day(1),
        updatedAt: day(1),
      },
      {
        id: at("shopkeeper"),
        name: "Keeper",
        email: `${named}@example.test`,
        handle: named,
        updatedAt: day(1),
      },
    ]);
    const product = (n: number, more: Record<string, unknown>) => ({
      id: at(`prod${n}`),
      kind: "PRODUCT",
      status: "ACTIVE",
      sellerId: other,
      title: `Prodüct "${n}"`,
      description: n % 2 ? null : "What it <b>is</b> 👍",
      deliverable: n % 3 ? `secret ${n}` : null,
      priceCoins: n,
      salesCount: n * 2,
      createdAt: day(20 - n),
      updatedAt: day(1),
      ...more,
    });
    await insert(
      db,
      "listing",
      [
        {},
        {},
        {},
        { status: "CANCELED" },
        { status: "CANCELED" },
        { sellerId: leaving },
        { sellerId: leaving, status: "CANCELED" },
        { sellerId: at("shopkeeper"), createdAt: day(3) },
        { sellerId: at("shopkeeper"), createdAt: day(3) },
        ...Array.from({ length: 38 }, () => ({ sellerId: member })),
      ].map((more, n) => product(n, more)),
    );
    await insert(
      db,
      "listing_purchase",
      [
        [1, member],
        [3, member],
        [2, admin],
        [5, admin],
      ].map(([n, buyerId]) => ({
        id: at(`bought${n}`),
        listingId: at(`prod${n}`),
        buyerId,
        pricePaid: 1,
      })),
    );
    const { rows } = await db.query('select handle from "user" where id = $1', [
      other,
    ]);
    return { seller: rows[0].handle, leaves: at("leaves").slice(-24), named };
  },
  cases: [
    {
      endpoint: "GET /api/market/listings",
      paths: (world) =>
        [
          "",
          "sort=price_asc",
          "sort=price_desc",
          "sort=recent",
          "sort=x",
          "sort=price_asc&sort=price_desc",
          "item=color.ocean",
          "item=color.ocean&sort=price_desc",
          "item=badge.star",
          "item=gone.item",
          "item=",
          `item=${"x".repeat(64)}`,
          `item=${"x".repeat(65)}`,
          `item=${"%F0%9F%91%8D".repeat(33)}`,
          "item=color.ocean&item=badge.star",
          ...["many", "four", "one"].map(
            (name) => `item=${id(world, name).slice(-60)}`,
          ),
        ].map((query) => `/api/market/listings?${query}`),
    },
    { endpoint: "GET /api/store/cards", paths: ["/api/store/cards"] },
    {
      endpoint: "GET /api/store/products",
      paths: ({ ids }) => [`/api/store/products?v=${ids.member}`],
    },
    {
      endpoint: "GET /api/storefront/creator/$userid",
      paths: (world) =>
        [
          world.ids.other,
          world.seeded.seller,
          world.seeded.seller!.toUpperCase(),
          world.ids.member,
          world.ids.banned,
          id(world, "leaving"),
          world.seeded.leaves,
          world.seeded.named,
          "nobody-at-all",
          "%F0%9F%91%8D",
          `%20${world.ids.other}`,
        ].map((name) => `/api/storefront/creator/${name}`),
    },
  ],
};
