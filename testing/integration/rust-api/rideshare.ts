import { createServer } from "node:http";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";
import { people } from "./rows";

/** One moment for every run of `put`, before any request, so that both servers show the rows' own times. */
const NOW = Date.now();
const hours = (n: number) => new Date(NOW + n * 3_600_000).toISOString();

const id = ({ ids }: World, name: string) => `${ids.member}-rs-${name}`;
const everyone = (world: World) => [
  ...Object.values(world.ids),
  ...["free", "blocked", "carless"].map((name) => id(world, name)),
];

/**
 * The maps' stand-in, on `INTEGRATION_OSM_FAKE_PORT`: both servers are started with `OSM_NOMINATIM_URL` and
 * `OSM_OSRM_URL` at it (scripts/ci/integration-against-image.sh). The public services allow about one request a second,
 * so what they say to one of two servers they need not say to the other.
 */
async function maps() {
  const port = Number(process.env.INTEGRATION_OSM_FAKE_PORT ?? 0);
  if (!port) return;
  const place = (label: string, lat: string, lon: string) => ({ display_name: label, lat, lon });
  const answer = (url: URL): unknown => {
    if (url.pathname === "/search") {
      const q = url.searchParams.get("q");
      if (q === "none at all") return [];
      if (q === "broken") return "{";
      if (q === "failing") return null;
      return [place(`${q}, "é" 👍`, "43.6500", "-79.38"), place("", "1", "2"), place("No place", "x", "2"), {}];
    }
    if (url.pathname === "/reverse") {
      const lat = url.searchParams.get("lat");
      if (lat === "1") return {};
      if (lat === "2") return null;
      return place(`At ${lat}, ${url.searchParams.get("lon")}`, "0", "0");
    }
    // Longitude first. From 1,1 there is no road, and from 2,2 the service fails.
    const from = url.pathname.split("/").at(-1)!.split(/[;,]|%2C|%3B/i);
    if (from[0] === "1") return { code: "NoRoute", routes: [] };
    if (from[0] === "2") return null;
    const coordinates = Array.from({ length: 1001 }, (_, i) => [-79.38 - i / 50_000, 43.65 + i / 20_000]);
    return { code: "Ok", routes: [{ distance: 6126.5, duration: 779.6, geometry: { coordinates } }] };
  };
  const server = createServer((request, response) => {
    const said = answer(new URL(request.url!, "http://maps"));
    response.writeHead(said === null ? 500 : 200, { "content-type": "application/json", connection: "close" });
    response.end(typeof said === "string" ? said : JSON.stringify(said));
  });
  await new Promise<void>((done, failed) => {
    server.once("error", failed);
    server.listen(port, "127.0.0.1", done);
  });
  // It goes when the tests do.
  server.unref();
}

/** Trips and drivers as they were before each request. */
async function put(world: World) {
  const { db, ids } = world;
  await people(
    db,
    ["free", "blocked", "carless"].map((name) => ({
      id: id(world, name),
      name: `rs ${name} é 🐈`,
      email: `${id(world, name)}@example.test`,
      emailVerified: true,
    })),
  );
  const all = everyone(world);
  await db.query(
    `delete from ride where "riderId" = any($1) or "driverId" = any($1)`,
    [all],
  );
  await db.query(`delete from rideshare_driver where "userId" = any($1)`, [
    all,
  ]);
  await db.query(`delete from ride_saved_place where "userId" = any($1)`, [
    all,
  ]);
  await insert(db, "user_block", [
    {
      id: id(world, "block"),
      blockerId: id(world, "blocked"),
      blockedId: ids.member,
      createdAt: hours(-100),
    },
  ]);
  const driver = (userId: string, status: string, more = {}) => ({
    id: `${userId}-car`,
    userId,
    status,
    vehicleMake: 'Make "é" <&>',
    vehicleModel: "Model",
    vehicleYear: 2020,
    vehicleColor: "red",
    licensePlate: "RMH 1",
    licenseNumber: "SECRET-LICENCE",
    vehicleClass: "RMH_XL",
    seats: 4,
    isOnline: false,
    lastLat: 51.5,
    lastLng: -0.125,
    locationUpdatedAt: hours(-1),
    ratingCount: 3,
    ratingTotal: 13,
    rejectionReason: status === "REJECTED" ? "blurred" : null,
    createdAt: hours(-500),
    updatedAt: hours(-500),
    ...more,
  });
  await insert(db, "rideshare_driver", [
    driver(ids.member, "APPROVED"),
    driver(ids.other, "APPROVED", { ratingCount: 0, ratingTotal: 0 }),
    driver(ids.admin, "PENDING", { reviewedAt: null }),
    driver(ids.banned, "APPROVED"),
    driver(id(world, "blocked"), "APPROVED"),
  ]);
  const ride = (
    name: string,
    riderId: string,
    driverId: string | null,
    status: string,
    more: Record<string, unknown>,
  ) => ({
    id: id(world, name),
    riderId,
    driverId,
    status,
    rideClass: "RMH_X",
    pickupLabel: `from ${name} 'é'`,
    pickupLat: 51.5,
    pickupLng: -0.1,
    dropoffLabel: `to ${name}`,
    dropoffLat: 51.6,
    dropoffLng: -0.2,
    distanceMeters: 12_345,
    durationSeconds: 600,
    estimatedFareCents: 1999,
    tipCents: 0,
    updatedAt: hours(-200),
    ...more,
  });
  const free = id(world, "free");
  await insert(db, "ride", [
    ride("driving", ids.other, ids.member, "IN_PROGRESS", {
      requestedAt: hours(-3),
      acceptedAt: hours(-2),
      notes: "ring twice",
    }),
    ride("riding", ids.member, ids.other, "ACCEPTED", {
      requestedAt: hours(-4),
      acceptedAt: hours(-2),
    }),
    // Accepted after the driver's last point, which is therefore not of this trip.
    ride("fresh", ids.member, ids.other, "ACCEPTED", {
      requestedAt: hours(-5),
      acceptedAt: hours(-0.5),
    }),
    ride("done", ids.member, ids.other, "COMPLETED", {
      requestedAt: hours(-30),
      acceptedAt: hours(-29),
      completedAt: hours(-28),
    }),
    ride("earned", ids.other, ids.member, "COMPLETED", {
      requestedAt: hours(-300),
      acceptedAt: hours(-299),
      completedAt: hours(-298),
      tipCents: 250,
      ratingByRider: 4,
      estimatedFareCents: 333,
    }),
    ride("week", free, ids.member, "COMPLETED", {
      requestedAt: hours(-40),
      acceptedAt: hours(-39),
      completedAt: hours(-38),
      estimatedFareCents: 90,
      distanceMeters: null,
    }),
    ride("cancelled", ids.member, ids.other, "CANCELLED", {
      requestedAt: hours(-50),
      acceptedAt: hours(-49),
      cancelledAt: hours(-48),
    }),
    ride("open", ids.member, null, "REQUESTED", { requestedAt: hours(-6) }),
    ride("free", free, null, "REQUESTED", { requestedAt: hours(-7) }),
    ride("soon", free, null, "SCHEDULED", {
      requestedAt: hours(-8),
      scheduledFor: hours(0.5),
    }),
    ride("later", free, null, "SCHEDULED", {
      requestedAt: hours(-9),
      scheduledFor: hours(50),
    }),
    ride("hidden", id(world, "blocked"), null, "REQUESTED", {
      requestedAt: hours(-10),
    }),
    ride("shut", ids.member, id(world, "blocked"), "ACCEPTED", {
      requestedAt: hours(-11),
      acceptedAt: hours(-3),
    }),
    ride("carless", ids.member, id(world, "carless"), "COMPLETED", {
      requestedAt: hours(-60),
      acceptedAt: hours(-59),
      completedAt: hours(-58),
    }),
    ride("pending", free, ids.admin, "ACCEPTED", {
      requestedAt: hours(-12),
      acceptedAt: hours(-11),
    }),
  ]);
  const message = (name: string, senderId: string, at: number) => ({
    id: id(world, `m${at}`),
    rideId: id(world, name),
    senderId,
    content: `"${at}" é 🐈 <&>`,
    createdAt: hours(at),
  });
  await insert(db, "ride_message", [
    message("driving", ids.other, -1.5),
    message("driving", ids.member, -1.4),
    message("done", ids.member, -28.5),
  ]);
  const place = (name: string, userId: string, at: number) => ({
    id: id(world, `p-${name}`),
    userId,
    label: name,
    address: "1 é Street",
    lat: 1.5,
    lng: -2,
    createdAt: hours(at),
  });
  await insert(db, "ride_saved_place", [
    place("home", ids.member, -2),
    place("work", ids.member, -3),
    place("theirs", ids.other, -2),
  ]);
}

const rows = (world: World) => {
  const values = [everyone(world)];
  return [
    {
      text: `select "userId", status, "vehicleMake", "vehicleModel", "vehicleYear", "vehicleColor", "licensePlate", "licenseNumber", "vehicleClass", seats, "isOnline", "lastLat", "lastLng", "locationUpdatedAt" is null as unplaced, "ratingCount", "ratingTotal", "reviewedById", "reviewedAt", "rejectionReason" from rideshare_driver where "userId" = any($1) order by "userId"`,
      values,
    },
    {
      text: `select id, status, "riderId", "driverId", "ratingByRider", "ratingByDriver", "tipCents" from ride where "riderId" = any($1) order by id`,
      values,
    },
    {
      text: `select "userId", label, address, lat, lng from ride_saved_place where "userId" = any($1) order by "userId", "createdAt"`,
      values,
    },
  ];
};

const write = (
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
  more: Partial<Case> = {},
): Case => ({ endpoint, paths, bodies, before: put, rows, ...more });

const read = (endpoint: string, paths: Case["paths"]): Case => ({
  endpoint,
  paths,
  before: put,
});

const car = {
  vehicleMake: " Ford ",
  vehicleModel: "Focus",
  vehicleYear: "2019",
  vehicleColor: "blue",
  licensePlate: "AB 12",
  licenseNumber: "L-1",
  vehicleClass: "RMH_GREEN",
  seats: 4,
};
const wrongCars = [
  car,
  ...[
    { vehicleMake: undefined },
    { vehicleMake: 1 },
    { vehicleMake: "  " },
    { vehicleModel: "x".repeat(61) },
    { vehicleYear: 1979 },
    { vehicleYear: 9999 },
    { vehicleYear: 1999.5 },
    { vehicleYear: "abc" },
    { vehicleYear: null },
    { vehicleYear: true },
    { vehicleYear: [2000] },
    { vehicleYear: [true] },
    { vehicleYear: {} },
    { vehicleColor: null },
    { licensePlate: "x".repeat(17) },
    { licenseNumber: [] },
    { vehicleClass: "RMH_TANK" },
    { vehicleClass: 2 },
    { vehicleClass: undefined },
    { seats: 0 },
    { seats: 9 },
    { seats: "3" },
    { seats: undefined },
  ].map((change) => ({ ...car, ...change })),
  JSON.stringify(car).replace('"2019"', "1e999"),
  JSON.stringify(car).replace('" Ford "', "1e999"),
];

export const rideshare: Domain = {
  name: "rideshare",
  async seed(world) {
    await maps();
    await put(world);
    return {};
  },
  cases: [
    read("GET /api/rideshare/driver", ["/api/rideshare/driver"]),
    write(
      "PATCH /api/rideshare/driver",
      ["/api/rideshare/driver"],
      [
        { isOnline: true },
        { isOnline: false },
        { isOnline: "true" },
        { isOnline: null },
        {},
      ],
    ),
    // Who has applied already is told so, whatever they send.
    write("POST /api/rideshare/driver", ["/api/rideshare/driver"], [car, {}]),
    // Who has not, or was refused, is checked and taken.
    write("POST /api/rideshare/driver", ["/api/rideshare/driver"], wrongCars, {
      readers: ["member", "admin"],
      before: async (world) => {
        await put(world);
        await world.db.query(
          `delete from rideshare_driver where "userId" = $1`,
          [world.ids.member],
        );
        await world.db.query(
          `update rideshare_driver set status = 'REJECTED', "rejectionReason" = 'no', "reviewedById" = $1, "reviewedAt" = $2, "isOnline" = true where "userId" = $1`,
          [world.ids.admin, hours(-400)],
        );
      },
    }),
    read("GET /api/rideshare/earnings", ["/api/rideshare/earnings"]),
    write(
      "POST /api/rideshare/location",
      ["/api/rideshare/location"],
      [
        { lat: 1.25, lng: 2 },
        { lat: 91, lng: 0 },
        { lat: 0, lng: -181 },
        { lat: "1", lng: 2 },
        { lat: 1 },
        {},
        '{"lat":1e999,"lng":1}',
      ],
    ),
    // With no trip under way, nothing is kept.
    write(
      "POST /api/rideshare/location",
      ["/api/rideshare/location"],
      [{ lat: 1, lng: 2 }],
      {
        before: async (world) => {
          await put(world);
          await world.db.query(
            `update ride set status = 'COMPLETED' where status in ('ACCEPTED', 'IN_PROGRESS') and "driverId" = any($1)`,
            [everyone(world)],
          );
        },
      },
    ),
    read("GET /api/rideshare/places", ["/api/rideshare/places"]),
    write(
      "POST /api/rideshare/places",
      ["/api/rideshare/places"],
      [
        { label: " l ", address: " a ", lat: 1, lng: 2 },
        { label: "l", address: "a", lat: 100, lng: 2 },
        { label: "", address: "a", lat: 1, lng: 2 },
        { label: "x".repeat(41), address: "a", lat: 1, lng: 2 },
        { label: "l", address: "x".repeat(301), lat: 1, lng: 2 },
        { label: "l", address: "a", lat: "1", lng: 2 },
        { label: "l", address: "a", lat: 1 },
        { label: 1 },
        '{"label":"l","address":"a","lat":1e999,"lng":1}',
        '{"label":1e999}',
        {},
      ],
    ),
    write(
      "POST /api/rideshare/places",
      ["/api/rideshare/places"],
      [{ label: "l", address: "a", lat: 1, lng: 2 }],
      {
        readers: ["member"],
        before: async (world) => {
          await put(world);
          await world.db.query(
            `insert into ride_saved_place (id, "userId", label, address, lat, lng)
             select $1::text || n, $2, 'l', 'a', 1, 1 from generate_series(1, 10) n`,
            [id(world, "full"), world.ids.member],
          );
        },
      },
    ),
    write("DELETE /api/rideshare/places/$id", (world) =>
      ["p-home", "p-theirs", "p-none"].map(
        (name) => `/api/rideshare/places/${id(world, name)}`,
      ),
    ),
    read("GET /api/rideshare/rides", [
      "/api/rideshare/rides",
      "/api/rideshare/rides?scope=available",
      "/api/rideshare/rides?scope=driving",
      "/api/rideshare/rides?scope=",
      "/api/rideshare/rides?scope=bogus",
      "/api/rideshare/rides?scope=available&scope=mine",
      "/api/rideshare/rides?scope=mine&scope=driving",
    ]),
    read("GET /api/rideshare/rides/$id/sync", (world) =>
      [
        "driving",
        "riding",
        "fresh",
        "done",
        "cancelled",
        "open",
        "free",
        "shut",
        "carless",
        "pending",
        "none",
      ].map((name) => `/api/rideshare/rides/${id(world, name)}/sync`),
    ),
    write(
      "POST /api/rideshare/rides/$id/rate",
      (world) =>
        ["done", "earned", "riding", "carless", "free", "none"].map(
          (name) => `/api/rideshare/rides/${id(world, name)}/rate`,
        ),
      [
        { rating: 5 },
        { rating: "4" },
        { rating: true },
        { rating: [3] },
        { rating: 0 },
        { rating: 6 },
        { rating: 2.5 },
        { rating: null },
        {},
      ],
    ),
    // The maps, as `maps` above answers for them. Without it a place that cannot be reached says 502, or the straight
    // line, on both.
    {
      endpoint: "GET /api/rideshare/geocode",
      paths: [
        "/api/rideshare/geocode?q=main%20street%20%26%2Fx",
        "/api/rideshare/geocode?q=none%20at%20all",
        "/api/rideshare/geocode?q=broken",
        "/api/rideshare/geocode?q=failing",
        "/api/rideshare/geocode?q=ab",
        "/api/rideshare/geocode",
      ],
    },
    {
      endpoint: "GET /api/rideshare/reverse",
      paths: [
        "/api/rideshare/reverse?lat=43.65&lng=-79.38",
        "/api/rideshare/reverse?lat=1e-7&lng=0",
        "/api/rideshare/reverse?lat=1&lng=1",
        "/api/rideshare/reverse?lat=2&lng=2",
        "/api/rideshare/reverse",
        "/api/rideshare/reverse?lat=91&lng=0",
        "/api/rideshare/reverse?lat=x&lng=0",
      ],
    },
    {
      endpoint: "GET /api/rideshare/directions",
      paths: [
        "/api/rideshare/directions?fromLat=43.65&fromLng=-79.38&toLat=43.7&toLng=-79.4",
        ...["RMH_X", "RMH_BIKE", "RMH_HELI", "nope"].map(
          (name) =>
            `/api/rideshare/directions?fromLat=43.65&fromLng=-79.38&toLat=43.7&toLng=-79.4&class=${name}`,
        ),
        "/api/rideshare/directions?fromLat=1&fromLng=1&toLat=1&toLng=2&class=RMH_XL",
        "/api/rideshare/directions?fromLat=2&fromLng=2&toLat=45&toLng=-73&class=RMH_XL",
        "/api/rideshare/directions?fromLat=91&fromLng=0&toLat=0&toLng=0",
        "/api/rideshare/directions",
      ],
    },
  ],
};
