import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const PATH = "/api/velum2099/contracts";
const route = (pickupX: number, dropX: number, seconds: unknown, more: object = {}) => ({
  pickupX,
  pickupZ: 0,
  dropX,
  dropZ: 0,
  seconds,
  ...more,
});

/** A record of `other` at 20 s from 6000 to 6300, and nothing else out there. */
async function reset({ db, ids }: World) {
  await db.query(`delete from velum_contract where "pickupX" >= 6000`);
  await insert(db, "velum_contract", [
    {
      id: "rust-velum-held",
      pickupX: 6000,
      pickupZ: 0,
      dropX: 6300,
      dropZ: 0,
      creatorId: ids.other,
      holderId: ids.other,
      bestCentis: 2000,
      runs: 3,
      createdAt: "2025-01-01",
      recordSetAt: "2025-01-01",
    },
  ]);
}

const rows = () => [
  {
    text: `select "pickupX", "pickupZ", "dropX", "dropZ", "creatorId", "holderId", "bestCentis", runs,
      "recordSetAt" from velum_contract where "pickupX" >= 6000 order by "pickupX", "dropX", "dropZ"`,
  },
];

const submit: Case = {
  endpoint: `POST ${PATH}`,
  paths: [PATH],
  before: reset,
  rows,
  bodies: [
    route(6600, 6900, 12.345),
    route(6000, 6300, 19.994),
    route(6000, 6300, 19.996),
    route(6000, 6300, 20),
    route(6000, 6300, 900, { extra: 1 }),
    // As fast as can be, and a hair faster: (540, 720) is a leg of 900 m, 16 s.
    { pickupX: 6000, pickupZ: 0, dropX: 6540, dropZ: 720, seconds: 16 },
    { pickupX: 6000, pickupZ: 0, dropX: 6540, dropZ: 720, seconds: 15.999999999999998 },
    { pickupX: 6000, pickupZ: 0, dropX: 6540, dropZ: 780, seconds: 100 },
    route(6600, 6660, 5),
    route(6600, 6600, 50),
    route(6600, 7560, 50),
    route(6600, 6900, 4.999),
    route(6600, 6900, 900.001),
    route(6600, 6900, "12"),
    route(6601, 6901, 12),
    route(6600.5, 6900, 12),
    route(60060, 60000, 12),
    '{"pickupX":-0,"pickupZ":0,"dropX":1e999,"dropZ":0,"seconds":12}',
    { pickupX: 6600 },
    [],
    "null",
  ],
};

export const velum2099: Domain = {
  name: "velum2099",
  async seed({ db, ids }) {
    const names = [ids.member, ids.other, ids.admin, null];
    await insert(
      db,
      "velum_contract",
      Array.from({ length: 34 }, (_, n) => ({
        id: `${ids.member}-velum${String(n).padStart(2, "0")}`,
        pickupX: n * 60,
        pickupZ: -60,
        dropX: n * 60,
        dropZ: 120,
        creatorId: ids.member,
        holderId: names[n % names.length],
        bestCentis: 1000 + n * 7,
        runs: n + 1,
        // Two at one moment.
        recordSetAt: new Date(Date.UTC(2026, 0, 1, 0, Math.floor(n / 2))).toISOString(),
      })),
    );
    await db.query(
      `insert into user_profile (id, "userId", "displayName", "updatedAt") values ($1, $2, 'Shown "so" 👍', now())
       on conflict ("userId") do update set "displayName" = excluded."displayName"`,
      [`${ids.other}-velum-profile`, ids.other],
    );
    return {};
  },
  cases: [{ endpoint: `GET ${PATH}`, paths: [PATH] }, submit],
};
