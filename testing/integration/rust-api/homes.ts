import type { Domain, World } from "./cases";
import { insert } from "./insert";

/** One moment for every time the rows are put back. */
const BEGUN = Date.now();
const ago = (days: number) => new Date(BEGUN - days * 86_400_000);

const of = (ids: World["ids"], name: string) => `${ids.member}-home-${name}`;

/** name, author, and what differs from a plain one. */
const listings = (ids: World["ids"]) =>
  (
    [
      // The member's own come first: a view of one's own is not counted, so two reads of it say the same.
      ["mine", ids.member, { priceDroppedAt: ago(2), priceCents: 140000 }],
      ["mine-sold", ids.member, { status: "SOLD" }],
      ["mine-taken", ids.member, { status: "REMOVED", moderatedAt: "2026-03-01T00:00:00.000Z" }],
      [
        "theirs",
        ids.other,
        {
          priceDroppedAt: ago(1),
          images: ["/a.jpg", "/b.jpg", "/c.jpg"],
          imageAlts: ["  A\ta\r\n\nroom\u0001\u0085 ", "é".repeat(400) + "👍".repeat(400)],
          aiImages: ["/b.jpg"],
          amenities: ["Parking", "Wi-Fi \"fast\""],
          availableFrom: "2026-05-01T00:00:00.000Z",
          sqft: 640,
          address: "1 Main <St>",
          postalCode: "14620",
          priceCents: 123456,
        },
      ],
      ["theirs-off", ids.other, { status: "RENTED", images: null, imageAlts: null, amenities: null, aiImages: null }],
      ["theirs-taken", ids.other, { status: "REMOVED", moderatedAt: "2026-03-01T00:00:00.000Z" }],
      ["room", ids.other, { propertyType: "ROOM", priceDroppedAt: ago(40) }],
      ["room-other", ids.admin, { propertyType: "ROOM" }],
      ["orphan", null, { listingType: "SALE", priceCents: 99999999 }],
      ["unsaved", ids.other, {}],
    ] as const
  ).map(([name, authorId, rest], n) => ({
    id: of(ids, name),
    authorId,
    status: "ACTIVE",
    listingType: "RENT",
    propertyType: "APARTMENT",
    title: `Home "${name}" 🏠`,
    description: "A place to <live> in, with a view.",
    priceCents: 150000,
    beds: n % 4,
    baths: 1.5,
    city: "Rochester",
    state: "NY",
    lat: 43.1566 + n / 1000,
    lng: -77.6088,
    amenities: [],
    images: [],
    aiImages: [],
    imageAlts: [],
    viewsCount: n,
    createdAt: new Date(Date.UTC(2026, 0, 1, 0, Math.floor(n / 2))).toISOString(),
    updatedAt: "2026-01-02T00:00:00.000Z",
    ...rest,
  }));

async function restore({ db, ids }: World) {
  const like = `${of(ids, "")}%`;
  const readers = Object.values(ids);
  await db.query(`delete from home_listing where id like $1`, [like]);
  await db.query(`delete from home_watch where "userId" = any($1)`, [readers]);
  await db.query(`delete from home_roommate_profile where "userId" = any($1)`, [readers]);
  await insert(db, "home_listing", listings(ids));
  const saved = [
    [ids.member, "theirs", { note: 'Ask about "the" <pets> 👍\nsoon', priceAlerts: false }],
    [ids.member, "theirs-off", {}],
    [ids.member, "theirs-taken", { note: "gone" }],
    [ids.member, "room", {}],
    [ids.member, "mine", {}],
    [ids.member, "orphan", {}],
    [ids.other, "theirs", { note: "not yours" }],
    [ids.other, "mine", {}],
    [ids.other, "room-other", {}],
    [ids.admin, "theirs", {}],
  ] as const;
  await insert(
    db,
    "home_favorite",
    saved.map(([userId, name, rest], n) => ({
      id: of(ids, `fav${n}`),
      userId,
      listingId: of(ids, name),
      createdAt: new Date(Date.UTC(2026, 1, 1, 0, Math.floor(n / 2))).toISOString(),
      ...rest,
    })),
  );
  const changes = [
    ["mine", 150000, 140000, "author", ago(2)],
    ["theirs", 100000, 123000, "feed", ago(20)],
    ["theirs", 133456, 123456, "author", ago(1)],
    ["theirs", 133000, 133456, "other", ago(10)],
    ["room", 160000, 150000, "author", ago(40)],
    ["unsaved", 0, 150000, "author", ago(3)],
    ["orphan", 100000000, 99999999, "feed", ago(3)],
    ...Array.from({ length: 22 }, (_, n) => ["room-other", 200000 + n * 333, 150000, "author", ago(50 + n)] as const),
  ] as const;
  await insert(
    db,
    "home_listing_price_change",
    changes.map(([name, oldCents, newCents, source, changedAt], n) => ({
      id: of(ids, `change${String(n).padStart(2, "0")}`),
      listingId: of(ids, name),
      oldCents,
      newCents,
      source,
      changedAt,
    })),
  );
  await insert(db, "home_roommate_profile", [
    { userId: ids.other, sleep: 1, guests: 2, cleanliness: 5, noise: 3, pets: "has", updatedAt: "2026-01-01" },
    { userId: ids.member, sleep: 4, guests: 2, cleanliness: 4, noise: 2, pets: "no", updatedAt: "2026-01-01" },
  ]);
  const watch = (name: string, userId: string, n: number, rest = {}) => ({
    id: of(ids, `watch-${name}`),
    userId,
    label: `Watch "${name}"`,
    propertyTypes: [],
    createdAt: new Date(Date.UTC(2026, 0, 1, 0, Math.floor(n / 2))).toISOString(),
    updatedAt: "2026-01-02T00:00:00.000Z",
    ...rest,
  });
  await insert(db, "home_watch", [
    watch("plain", ids.member, 0),
    watch("full", ids.member, 1, {
      listingType: "SALE",
      propertyTypes: ["HOUSE", "ROOM"],
      locationLabel: "Near <me>",
      lat: 43.1,
      lng: -77.5,
      radiusKm: 25,
      minPriceCents: 1,
      maxPriceCents: 123456789,
      minBeds: 2,
      minBaths: 1.5,
      petsRequired: true,
      active: false,
    }),
    watch("none", ids.member, 2, { propertyTypes: null }),
    watch("theirs", ids.other, 0),
    // `admin` has as many as one may.
    ...Array.from({ length: 50 }, (_, n) => watch(`many${n}`, ids.admin, n)),
  ]);
}

const listingRows = ({ ids }: World) => {
  const values = [`${of(ids, "")}%`];
  return [
    {
      text: `select id, status::text, "viewsCount", "updatedAt", "moderatedAt" from home_listing where id like $1 order by id`,
      values,
    },
    {
      text: `select "listingId", "userId", "priceAlerts", "priceNoticeAt", note, "createdAt" from home_favorite
        where "listingId" like $1 order by "listingId", "userId"`,
      values,
    },
    { text: `select count(*) from home_listing_price_change where "listingId" like $1`, values },
  ];
};

const watchRows = ({ ids }: World) => [
  {
    text: `select "userId", label, "listingType"::text, "propertyTypes"::text[], "locationLabel", lat, lng, "radiusKm",
        "minPriceCents", "maxPriceCents", "minBeds", "minBaths", "petsRequired", active, "lastNotifiedAt", "createdAt",
        "updatedAt" from home_watch where "userId" = any($1) order by "userId", "createdAt", label`,
    values: [Object.values(ids)],
  },
];

const roommateRows = ({ ids }: World) => [
  {
    text: `select * from home_roommate_profile where "userId" = any($1) order by "userId"`,
    values: [Object.values(ids)],
  },
];

const NAMES = [
  "mine",
  "mine-sold",
  "mine-taken",
  "theirs",
  "theirs-off",
  "theirs-taken",
  "room",
  "room-other",
  "orphan",
  "unsaved",
  "none",
];
const at =
  (suffix: string, names = NAMES) =>
  ({ ids }: World) =>
    names.map((name) => `/api/homes/listings/${of(ids, name)}${suffix}`);

const newWatch = (rest: Record<string, unknown> = {}) => ({ label: "  New <one> 👍 ", ...rest });

export const homes: Domain = {
  name: "homes",
  async seed(world) {
    // Its own statement inside, so that it looks after it has waited: Node does not wait for a view it counts.
    await world.db.query(
      `create or replace function rust_home_views(text) returns jsonb language plpgsql volatile as $$
       begin perform pg_sleep(0.1);
       return (select jsonb_agg(jsonb_build_array(id, status, "viewsCount", "updatedAt" > '2026-06-01') order by id)
         from home_listing where id like $1); end $$`,
    );
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/homes/listings",
      paths: [
        "/api/homes/listings?scope=mine",
        "/api/homes/listings?scope=favorites",
        "/api/homes/listings?scope=mine&scope=browse&location=x",
      ],
      before: restore,
      nodes: () => [
        "/api/homes/listings",
        "/api/homes/listings?scope=browse",
        "/api/homes/listings?scope=Mine&type=RENT",
        "/api/homes/listings?lat=43&lng=-77",
      ],
    },
    {
      endpoint: "GET /api/homes/listings/$id",
      // The first ones count no view for `member` or `other`, who are asked twice in a row.
      paths: at("", ["theirs-taken", ...NAMES]),
      before: restore,
      rows: ({ ids }) => [{ text: `select rust_home_views($1)`, values: [`${of(ids, "")}%`] }],
    },
    {
      endpoint: "DELETE /api/homes/listings/$id",
      paths: at("", ["mine", "theirs", "orphan", "mine-taken", "none"]),
      before: restore,
      rows: listingRows,
    },
    {
      endpoint: "POST /api/homes/listings/$id/favorite",
      paths: at("/favorite", ["unsaved", "theirs", "theirs-off", "theirs-taken", "mine", "none"]),
      before: restore,
      rows: listingRows,
    },
    {
      endpoint: "DELETE /api/homes/listings/$id/favorite",
      paths: at("/favorite", ["theirs", "unsaved", "mine", "none"]),
      before: restore,
      rows: listingRows,
    },
    {
      endpoint: "PUT /api/homes/listings/$id/favorite/alerts",
      paths: at("/favorite/alerts", ["theirs", "unsaved", "none"]),
      bodies: [{ enabled: true }, { enabled: false }, { enabled: "true" }, {}, null],
      before: restore,
      rows: listingRows,
    },
    {
      endpoint: "PUT /api/homes/listings/$id/favorite/note",
      paths: at("/favorite/note", ["theirs", "unsaved", "none"]),
      bodies: [
        { note: "  A\r\nnote\rwith\u0001 <tags> 👍 \u007f\t" },
        { note: "" },
        { note: " \u0002 " },
        { note: "👍".repeat(1000) },
        { note: "👍".repeat(1001) },
        { note: `a${"👍".repeat(2500)}` },
        { note: "a".repeat(1000) + " ".repeat(3000) },
        { note: "a".repeat(4001) },
        { note: null },
        {},
      ],
      before: restore,
      rows: listingRows,
    },
    {
      endpoint: "GET /api/homes/listings/$id/prices",
      paths: at("/prices"),
      before: restore,
    },
    {
      endpoint: "GET /api/homes/listings/$id/roommate",
      paths: at("/roommate", ["room", "room-other", "theirs", "mine", "orphan", "none"]),
      before: restore,
    },
    {
      endpoint: "GET /api/homes/roommate",
      paths: ["/api/homes/roommate"],
      before: restore,
    },
    {
      endpoint: "PUT /api/homes/roommate",
      paths: ["/api/homes/roommate"],
      bodies: [
        { sleep: 1, guests: 5, cleanliness: 3, noise: 2, pets: "fine", extra: 1 },
        { sleep: 0, guests: 5, cleanliness: 3, noise: 2, pets: "fine" },
        { sleep: 1.5, guests: 5, cleanliness: 3, noise: 2, pets: "fine" },
        { sleep: 1, guests: 6, cleanliness: 3, noise: 2, pets: "fine" },
        { sleep: 1, guests: 5, cleanliness: "3", noise: 2, pets: "fine" },
        { sleep: 1, guests: 5, cleanliness: 3, noise: 2, pets: "cat" },
        { sleep: 1, guests: 5, cleanliness: 3, noise: 2 },
        {},
      ],
      before: restore,
      rows: roommateRows,
    },
    {
      endpoint: "GET /api/homes/compare",
      paths: ({ ids }) => {
        const list = (...names: string[]) =>
          `/api/homes/compare?ids=${names.map((name) => of(ids, name)).join(",")}`;
        return [
          list("theirs", "room", "mine", "orphan"),
          list("room", "theirs", "room"),
          list("theirs-off", "theirs-taken", "unsaved", "none"),
          list("theirs", "room", "mine", "orphan", "theirs-off"),
          `${list("theirs")},%20,,!`,
          `${list("theirs")},%20,,a%20b,${"x".repeat(65)}`,
          "/api/homes/compare?ids=",
          "/api/homes/compare?ids=12,3,__proto__x",
          `/api/homes/compare?ids=${"a,".repeat(501)}`,
          "/api/homes/compare?ids=a.b",
          "/api/homes/compare",
        ];
      },
      before: restore,
    },
    {
      endpoint: "GET /api/homes/watches",
      paths: ["/api/homes/watches"],
      before: restore,
    },
    {
      endpoint: "POST /api/homes/watches",
      paths: ["/api/homes/watches"],
      bodies: [
        newWatch(),
        newWatch({
          listingType: "RENT",
          propertyTypes: ["APARTMENT", "ROOM", "ROOM"],
          locationLabel: "x".repeat(200),
          lat: -90,
          lng: 180,
          radiusKm: 1.5,
          minPrice: 0.005,
          maxPrice: 20_000_000.125,
          minBeds: 0,
          minBaths: 2.5,
          petsRequired: true,
          active: false,
        }),
        newWatch({ listingType: null, locationLabel: "", lat: null, radiusKm: null, minPrice: null, minBeds: null }),
        newWatch({ maxPrice: 100_000_000 }),
        newWatch({ radiusKm: 500.5 }),
        newWatch({ radiusKm: 0 }),
        newWatch({ lat: 91 }),
        newWatch({ minBeds: 1.5 }),
        newWatch({ minPrice: -1 }),
        newWatch({ propertyTypes: null }),
        newWatch({ propertyTypes: ["CASTLE"] }),
        newWatch({ propertyTypes: Array(7).fill("ROOM") }),
        newWatch({ petsRequired: null }),
        newWatch({ listingType: "LEASE" }),
        newWatch({ label: "   " }),
        newWatch({ label: "a".repeat(121) }),
        newWatch({ label: "👍".repeat(61), locationLabel: "👍".repeat(101) }),
        newWatch({ label: `a${"👍".repeat(119)}`, locationLabel: `a${"👍".repeat(199)}` }),
        newWatch({ label: "👍".repeat(121) }),
        {},
        "{",
      ],
      before: restore,
      rows: watchRows,
    },
    {
      endpoint: "PATCH /api/homes/watches",
      paths: ["/api/homes/watches"],
      bodies: ({ ids }) => [
        { id: of(ids, "watch-plain"), active: false },
        { id: of(ids, "watch-full"), active: true },
        { id: of(ids, "watch-theirs"), active: false },
        { id: "none", active: false },
        { id: "", active: false },
        { id: "x".repeat(65), active: false },
        { id: "a" },
        {},
      ],
      before: restore,
      rows: watchRows,
    },
    {
      endpoint: "DELETE /api/homes/watches",
      paths: ({ ids }) =>
        [
          `?id=${of(ids, "watch-plain")}`,
          `?id=%20${of(ids, "watch-theirs")}%20`,
          "?id=none",
          "?id=%20",
          "?id=",
          "",
        ].map((query) => `/api/homes/watches${query}`),
      before: restore,
      rows: watchRows,
    },
  ],
};
