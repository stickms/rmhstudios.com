/** The feature flags, the desk's side of rides, and the queue of appeals. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-swi-${name}`.slice(-38);
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const short = ({ ids }: World) => ids.member.slice(-6).toLowerCase();
const handle = (world: World, name: string) => `${name}${short(world)}`;

async function flags(world: World) {
  const { db, ids } = world;
  await db.query("delete from feature_flag");
  await db.query(
    "delete from admin_audit_log where \"targetType\" = 'feature_flag'",
  );
  const flag = (key: string, more: Record<string, unknown> = {}) => ({
    key,
    enabled: true,
    rolloutPercent: 50,
    description: "d é",
    createdAt: day(1),
    updatedAt: day(2),
    ...more,
  });
  await insert(db, "feature_flag", [
    flag("case.half", {
      allowUserIds: [id(world, "a"), "nobody-at-all"],
      denyUserIds: [id(world, "b")],
    }),
    flag("case.full", { rolloutPercent: 100 }),
    flag("case.off", { enabled: false }),
    flag("case.none", { allowUserIds: null, denyUserIds: null }),
    flag("case.packed", {
      allowUserIds: Array.from({ length: 200 }, (_, n) => `u${n}`),
    }),
  ]);
  await insert(
    db,
    "admin_audit_log",
    Array.from({ length: 23 }, (_, n) => ({
      id: `${id(world, "log")}-${String(n).padStart(2, "0")}`.slice(-38),
      adminId: ids.admin,
      action: "flag.upsert",
      targetType: "feature_flag",
      targetId: "case.half",
      detail: n % 2 ? `on · ${n}%` : null,
      createdAt: day(1 + Math.floor(n / 2)),
    })),
  );
}

const flagRows = () => [
  {
    text: `select key, enabled, "rolloutPercent", description, "updatedBy", "allowUserIds", "denyUserIds"
      from feature_flag order by key`,
  },
  {
    text: `select action, "targetId", detail from admin_audit_log where "targetType" = 'feature_flag'
      and "createdAt" > '2026-06-01' order by action, "targetId", detail`,
  },
];

async function drivers(world: World) {
  const { db, ids } = world;
  await db.query("delete from ride");
  await db.query("delete from rideshare_driver");
  await db.query(
    "delete from admin_audit_log where \"targetType\" = 'rideshare_driver'",
  );
  const driver = (
    name: string,
    userId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: id(world, name),
    userId,
    vehicleMake: "Make",
    vehicleModel: "Model",
    vehicleYear: 2020,
    vehicleColor: "red é",
    licensePlate: name,
    createdAt: day(2),
    updatedAt: day(2),
    ...more,
  });
  await insert(db, "rideshare_driver", [
    driver("waiting", ids.member),
    driver("earlier", ids.other, { createdAt: day(1), licenseNumber: "L" }),
    driver("done", ids.admin, {
      status: "APPROVED",
      reviewedAt: day(3),
    }),
    driver("no", ids.banned, {
      status: "REJECTED",
      rejectionReason: "why",
      reviewedAt: day(3),
    }),
  ]);
  const ride = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, `ride-${name}`),
    riderId: ids.member,
    pickupLabel: `From ${name}`,
    pickupLat: 1,
    pickupLng: 2,
    dropoffLabel: "To 100% é",
    dropoffLat: 3,
    dropoffLng: 4,
    requestedAt: day(5),
    updatedAt: day(5),
    ...more,
  });
  await insert(db, "ride", [
    ride("one"),
    ride("two", {
      driverId: ids.other,
      status: "COMPLETED",
      requestedAt: day(6),
      completedAt: day(7),
      distanceMeters: 5,
      estimatedFareCents: 900,
    }),
  ]);
}

const driverRows = (world: World) => [
  {
    text: `select "licensePlate", status, "rejectionReason", "reviewedById", "reviewedAt" is null as unread
      from rideshare_driver order by "licensePlate"`,
  },
  {
    text: `select action, "targetId", detail from admin_audit_log where "targetType" = 'rideshare_driver'
      and "adminId" = $1 order by 1, 2, 3`,
    values: [world.ids.admin],
  },
];

async function appeals(world: World) {
  const { db, ids } = world;
  await db.query("delete from user_strike where id like '%-swi-%'");
  const strike = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId: ids.member,
    adminId: ids.admin,
    reason: `Strike ${name}`,
    createdAt: day(1),
    appealStatus: "PENDING",
    appealText: "please é",
    appealedAt: day(3),
    ...more,
  });
  const decided = (name: string, status: string, n: number) =>
    strike(name, {
      appealStatus: status,
      appealAdminId: ids.other,
      appealNote: "note",
      decidedAt: day(n),
    });
  await insert(db, "user_strike", [
    strike("p1", { appealedAt: day(2), expiresAt: day(9) }),
    strike("p2", { entityType: "rmhark", entityId: "x" }),
    strike("p3"),
    strike("p4", { appealedAt: day(4), userId: ids.other }),
    decided("u1", "UPHELD", 5),
    decided("u2", "UPHELD", 6),
    decided("u3", "UPHELD", 6),
    decided("o1", "OVERTURNED", 7),
    strike("none", { appealStatus: "NONE", appealedAt: null }),
  ]);
}

const FLAGS = "/api/admin/flags";
const RIDES = "/api/admin/rideshare";

export const adminSwitches: Domain = {
  name: "admin-switches",
  async seed(world) {
    await insert(
      world.db,
      "user",
      ["a", "b", "c"].map((name) => ({
        id: id(world, name),
        name: `Named ${name}`,
        email: `${id(world, name)}@example.test`,
        handle: handle(world, name),
        updatedAt: day(1),
      })),
    );
    return {};
  },
  cases: [
    { endpoint: `GET ${FLAGS}`, paths: [FLAGS], before: flags },
    {
      endpoint: `PUT ${FLAGS}`,
      paths: [FLAGS],
      bodies: [
        { key: "case.half", enabled: false, rolloutPercent: 3 },
        { key: "case.new", enabled: true, description: " new é " },
        { key: "Case", enabled: true },
        { key: "a", enabled: true },
        { key: "case.new", enabled: "yes" },
        { key: "case.new", enabled: true, rolloutPercent: 101 },
        { key: "case.new", enabled: true, rolloutPercent: 1.5 },
        { key: "case.new", enabled: true, description: "x".repeat(281) },
        {},
      ],
      before: flags,
      rows: flagRows,
    },
    {
      endpoint: `DELETE ${FLAGS}`,
      paths: [FLAGS],
      bodies: [
        { key: "case.half" },
        { key: "case.none" },
        { key: "case.full" },
        { key: "case.missing" },
        { key: "BAD" },
        {},
      ],
      before: flags,
      rows: flagRows,
    },
    {
      endpoint: `GET ${FLAGS}/$key/check`,
      paths: (world: World) =>
        [
          "case.half",
          "case.full",
          "case.off",
          "case.none",
          "case.missing",
          "BAD",
        ]
          .flatMap((key) =>
            ["a", "b", "c"].map(
              (name) =>
                `${FLAGS}/${key}/check?handle=%20@${handle(world, name).toUpperCase()}`,
            ),
          )
          .concat(
            `${FLAGS}/case.half/check?handle=nobody-here`,
            `${FLAGS}/case.half/check?handle=@`,
            `${FLAGS}/case.half/check`,
          ),
      before: flags,
    },
    {
      endpoint: `GET ${FLAGS}/$key/history`,
      paths: (world: World) => [
        `${FLAGS}/case.half/history`,
        `${FLAGS}/case.half/history?cursor=${`${id(world, "log")}-03`.slice(-38)}`,
        `${FLAGS}/case.half/history?cursor=nothing`,
        `${FLAGS}/case.half/history?cursor=`,
        `${FLAGS}/case.full/history`,
        `${FLAGS}/BAD/history`,
      ],
      before: flags,
    },
    {
      endpoint: `GET ${FLAGS}/$key/targeting`,
      paths: ["case.half", "case.none", "case.missing", "BAD"].map(
        (key) => `${FLAGS}/${key}/targeting`,
      ),
      before: flags,
    },
    {
      endpoint: `PUT ${FLAGS}/$key/targeting`,
      paths: [
        "case.half",
        "case.packed",
        "case.none",
        "case.missing",
        "BAD",
      ].map((key) => `${FLAGS}/${key}/targeting`),
      bodies: (world: World) => [
        { list: "allow", add: [` @${handle(world, "c").toUpperCase()}`] },
        { list: "allow", add: [handle(world, "b")] },
        { list: "deny", add: [handle(world, "a"), handle(world, "a")] },
        { list: "allow", remove: ["nobody-at-all", id(world, "a"), "u1"] },
        { list: "allow", add: [handle(world, "a")] },
        { list: "allow", add: ["nobody-here", handle(world, "a")] },
        { list: "allow" },
        { list: "allow", add: [""] },
        { list: "allow", add: Array(11).fill("a") },
        { list: "both", add: ["a"] },
      ],
      before: flags,
      rows: flagRows,
    },
    {
      endpoint: `GET ${RIDES}/applications`,
      paths: [
        "",
        "?status=PENDING",
        "?status=APPROVED",
        "?status=REJECTED",
        "?status=x",
      ].map((query) => `${RIDES}/applications${query}`),
      before: drivers,
    },
    {
      endpoint: `PATCH ${RIDES}/applications`,
      paths: [`${RIDES}/applications`],
      bodies: (world: World) => [
        { id: id(world, "waiting"), action: "approve", rejectionReason: "r" },
        {
          id: id(world, "waiting"),
          action: "reject",
          rejectionReason: " bad é ",
        },
        { id: id(world, "waiting"), action: "reject", rejectionReason: "  " },
        { id: id(world, "waiting"), action: "reject" },
        { id: id(world, "done"), action: "reject" },
        { id: "nothing", action: "approve" },
        { id: "", action: "approve" },
        { id: id(world, "waiting"), action: "wait" },
        "not json",
      ],
      before: drivers,
      rows: driverRows,
    },
    {
      endpoint: `GET ${RIDES}/rides`,
      paths: [
        "",
        "?status=COMPLETED",
        "?status=nope",
        "?q=%20from%20one%20",
        "?q=100%25",
        "?q=nothing-here",
        "?q=%20",
      ].map((query) => `${RIDES}/rides${query}`),
      before: drivers,
    },
    {
      endpoint: "GET /api/admin/appeals",
      paths: (world: World) =>
        [
          "",
          "?status=UPHELD",
          "?status=OVERTURNED",
          "?status=other",
          "?limit=2",
          `?limit=2&cursor=${id(world, "p2")}`,
          `?status=UPHELD&limit=1&cursor=${id(world, "u2")}`,
          "?cursor=nothing",
          "?limit=900",
        ].map((query) => `/api/admin/appeals${query}`),
      before: appeals,
      anyOrder: ["counts"],
    },
  ],
};
