import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const own = ({ ids }: World, name: string) => `${ids.member}-sl-${name}`;

/** A product on sale, one taken down, somebody else's; listings in every state; two wishes. */
export async function plant(world: World) {
  const { db, ids } = world;
  const { member, other } = ids;
  const when = "2026-03-01T00:00:00.000Z";
  await db.query("delete from listing where id like $1", [`${member}-sl-%`]);
  const product = (name: string, more: Record<string, unknown>) => ({
    id: own(world, name),
    kind: "PRODUCT",
    sellerId: member,
    status: "ACTIVE",
    title: `Thing ${name}`,
    description: "what it is",
    deliverable: "the secret",
    priceCoins: 50,
    salesCount: 3,
    createdAt: when,
    updatedAt: when,
    ...more,
  });
  const cosmetic = (name: string, more: Record<string, unknown>) => ({
    id: own(world, name),
    kind: "COSMETIC",
    sellerId: member,
    inventoryId: own(world, `inv-${name}`),
    itemId: "badge.star",
    priceCoins: 40,
    createdAt: when,
    updatedAt: when,
    ...more,
  });
  await insert(db, "listing", [
    product("sale", {}),
    product("down", { status: "CANCELED", description: null, deliverable: null }),
    product("theirs", { sellerId: other }),
    cosmetic("active", { status: "ACTIVE" }),
    cosmetic("held", { status: "HELD" }),
    cosmetic("sold", { status: "SOLD" }),
    cosmetic("gone", { status: "CANCELED" }),
    cosmetic("others", { status: "ACTIVE", sellerId: other }),
  ]);
  await insert(db, "listing_purchase", [
    { id: own(world, "bought"), listingId: own(world, "sale"), buyerId: other, pricePaid: 50 },
  ]);
  await db.query(
    `delete from wishlist_entry where "userId" = any($1) and "entityId" like 'sl-%'`,
    [Object.values(ids)],
  );
  await db.query(
    `insert into wishlist_entry (id, "userId", "entityType", "entityId", "targetPrice", "createdAt") values ($1, $2, 'shop_item', 'sl-there', 5, $3), ($4, $5, 'shop_item', 'sl-there', null, $3)`,
    [own(world, "wish1"), member, when, own(world, "wish2"), other],
  );
}

const listings: Case["rows"] = (world) => [
  {
    text: `select id, status::text, title, description, deliverable, "priceCoins", "salesCount", "buyerId",
             "closedAt" is not null as closed, "updatedAt" > '2026-03-02' as changed
           from listing where id like $1 order by 1`,
    values: [`${world.ids.member}-sl-%`],
  },
  {
    text: `select "listingId", "buyerId" from listing_purchase where "listingId" like $1 order by 1`,
    values: [`${world.ids.member}-sl-%`],
  },
];

const wishes: Case["rows"] = (world) => [
  {
    text: `select "userId", "entityType", "entityId", "targetPrice" from wishlist_entry
           where "userId" = any($1) and "entityId" like 'sl-%' order by 1, 2, 3`,
    values: [Object.values(world.ids)],
  },
];

const written = (
  endpoint: string,
  paths: Case["paths"],
  rows: Case["rows"],
  bodies?: Case["bodies"],
): Case => ({ endpoint, paths, bodies, rows, before: plant });

const products = (world: World) =>
  ["sale", "down", "theirs", "active", "nope"].map(
    (name) => `/api/storefront/products/${own(world, name)}`,
  );

const PATCHES: unknown[] = [
  { title: "  New title  " },
  { title: "  " },
  { description: null, deliverable: "  ", price: 1_000_000, active: false },
  { description: " d ", deliverable: null, price: 1, active: true },
  { description: "" },
  {},
  "",
  "{",
  null,
  [],
  "3",
  '"x"',
  "true",
  { title: null },
  { title: 3 },
  { title: "a" },
  { title: "x".repeat(81) },
  { description: 3 },
  { description: "x".repeat(501) },
  { price: "1" },
  { price: null },
  { price: 1.5 },
  { price: 0 },
  { price: 1_000_001 },
  '{"price":1e300}',
  '{"price":-1e300}',
  '{"price":1e999}',
  '{"price":-1e999}',
  { price: 9007199254740992 },
  { deliverable: {} },
  { deliverable: "x".repeat(2001) },
  { active: "yes" },
  { active: null },
  { title: "a", price: 0 },
  { extra: 1 },
];

const WISHES: unknown[] = [
  { entityType: "shop_item", entityId: "sl-there" },
  { entityType: "shop_item", entityId: "sl-there", targetPrice: null },
  { entityType: "shop_item", entityId: "sl-there", targetPrice: 0 },
  { entityType: "market_cosmetic", entityId: "sl-new", targetPrice: 1_000_000 },
  { entityType: "creator_builds", entityId: "sl-new" },
  { entityType: "other", entityId: "sl-new" },
  { entityType: "shop_item", entityId: "" },
  { entityType: "shop_item", entityId: "sl-new", targetPrice: -1 },
  { entityType: "shop_item", entityId: "sl-new", targetPrice: 1.5 },
  { entityType: "shop_item" },
  {},
  "{",
];

export const selling: Domain = {
  name: "selling",
  cases: [
    written(
      "PATCH /api/storefront/products/$id",
      products,
      listings,
      PATCHES.slice(0, 3),
    ),
    // Every body, on one's own product alone: each pair of requests takes a fresh start.
    {
      ...written(
        "PATCH /api/storefront/products/$id",
        (world) => [`/api/storefront/products/${own(world, "sale")}`],
        listings,
        PATCHES,
      ),
      readers: ["member"],
    },
    written("DELETE /api/storefront/products/$id", products, listings),
    written("POST /api/wishlist", ["/api/wishlist"], wishes, WISHES),
    written("DELETE /api/wishlist", ["/api/wishlist"], wishes, WISHES),
    written(
      "DELETE /api/market/listings/$id",
      (world) =>
        ["active", "held", "sold", "gone", "others", "sale", "nope"].map(
          (name) => `/api/market/listings/${own(world, name)}`,
        ),
      listings,
    ),
  ],
};
