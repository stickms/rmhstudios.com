import type { Case, Domain, World } from "./cases";

const preset = ({ ids }: World, name: string) => `${ids.member}-lk-${name}`;

const WORN: [string, string, boolean][] = [
  ["color.ocean", "NAME_COLOR", true],
  ["color.sunset", "NAME_COLOR", false],
  ["badge.star", "BADGE", true],
  ["site.aurora", "SITE_THEME", false],
];

/** What `other` and `admin` own and wear, and their saved looks. `banned` owns nothing. */
export async function plant(world: World) {
  const { db, ids } = world;
  for (const user of [ids.member, ids.other, ids.admin])
    for (const [item, kind, equipped] of WORN)
      await db.query(
        `insert into user_inventory (id, "userId", "itemId", kind, equipped) values ($1, $2, $3, $4::text::"ShopItemKind", $5)
         on conflict ("userId", "itemId") do update set equipped = excluded.equipped`,
        [`${user}-lk-${item}`, user, item, kind, equipped],
      );
  await db.query('delete from loadout_preset where "userId" = any($1)', [
    [ids.other, ids.admin],
  ]);
  await db.query('delete from loadout_preset where id like $1', [
    `${ids.member}-lk-%`,
  ]);
  const look = (name: string, user: string, items: string[] | null) =>
    db.query(
      `insert into loadout_preset (id, "userId", name, "itemIds", "createdAt", "updatedAt") values ($1, $2, $3, $4, $5, $5)`,
      [preset(world, name), user, name, items, new Date(Date.UTC(2026, 0, 2))],
    );
  await look("plain", ids.other, ["color.sunset", "badge.star", "not.owned", "color.sunset"]);
  await look("none", ids.other, ["not.owned"]);
  await look("empty", ids.other, null);
  await look("theirs", ids.admin, ["color.ocean"]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select "userId", "itemId", equipped from user_inventory where "userId" = any($1) order by 1, 2`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select "userId", name, "itemIds" from loadout_preset where "userId" = any($1) order by 1, 2`,
    values: [Object.values(world.ids)],
  },
];

const written = (
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
): Case => ({ endpoint, paths, bodies, before: plant, rows });

const looks = (suffix: string) => (world: World) =>
  ["plain", "none", "empty", "theirs", "nope"].map(
    (name) => `/api/shop/loadouts/${preset(world, name)}${suffix}`,
  );

export const locker: Domain = {
  name: "locker",
  cases: [
    written("POST /api/shop/equip", ["/api/shop/equip"], [
      { itemId: "color.sunset", equipped: true },
      { itemId: "color.ocean", equipped: false },
      { itemId: "site.aurora", equipped: true, extra: 1 },
      { itemId: "color.fire", equipped: true },
      { itemId: "gone.item", equipped: true },
      { itemId: "color.sunset", equipped: "true" },
      { itemId: "", equipped: true },
      { itemId: "x".repeat(65), equipped: true },
      { itemId: "color.sunset" },
      {},
      "",
      "{",
      null,
    ]),
    {
      endpoint: "GET /api/shop/search",
      paths: [
        "",
        "q=",
        "q=a",
        "q=oc",
        "q=%20OCEAN%20",
        "q=color",
        "q=theme&mode=giftable",
        "q=theme&mode=tradable",
        "q=color&mode=tradable",
        "q=badge&mode=any",
        "q=zzzz",
        `q=${"x".repeat(60)}`,
        `q=${"x".repeat(61)}`,
        "q=oc&mode=x",
        "q=zz&q=ocean",
        "q=%F0%9F%91%8D",
      ].map((query) => `/api/shop/search?${query}`),
    },
    written("POST /api/shop/loadouts", ["/api/shop/loadouts"], [
      { name: "plain" },
      { name: "  a  " },
      { name: "New \"look\" 👷" },
      { name: " " },
      { name: "x".repeat(41) },
      { name: 3 },
      {},
      "{",
    ]),
    written("DELETE /api/shop/loadouts/$id", looks("")),
    written("POST /api/shop/loadouts/$id/apply", looks("/apply")),
  ],
};
