import type { Case, Domain, World } from "./cases";

/** Ids of this run's exchanges: `<member>-ex-<name>`. */
const ex = ({ ids }: World, name: string) => `${ids.member}-ex-${name}`;
const extra = ({ ids }: World) => `${ids.member}-ex-person`;
const BASE = Date.now();
/** A moment so many days from when the tests began, the same for both servers. */
const day = (n: number, ms = 0) => new Date(BASE + n * 86_400_000 + ms);

const track = (n: number) => ({
  id: `track000000${n}`,
  title: `Sông "${n}"`,
  artist: "A",
  albumArt: "https://i.scdn.co/image/a",
  previewUrl: null,
});

/** Every state an exchange can be in, as it was before the request. */
export async function plant(world: World) {
  const { db, ids } = world;
  const { member, other, admin } = ids;
  const users = Object.values(ids);
  await db.query(
    `insert into "user" (id, name, email, handle, "updatedAt") values ($1, 'Nóbody', $1 || '@example.test', $2, now()) on conflict do nothing`,
    [extra(world), `Xx_${extra(world).slice(-30)}`],
  );
  await db.query(
    // By title too: a session kept from an earlier run is another member's.
    `delete from gift_exchange where "organizerId" = any($1) or id like $2 or title = 'New one'`,
    [users, `${member}-ex-%`],
  );
  const exchange = (
    name: string,
    at: number,
    organizerId: string,
    more: Record<string, unknown> = {},
  ) =>
    db.query(
      `insert into gift_exchange (id, "organizerId", kind, title, theme, budget, "drawAt", "revealAt", status, "singleCycle", "createdAt")
       values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)`,
      [
        ex(world, name),
        organizerId,
        more.kind ?? "GIFT",
        `Exchange "${name}"`,
        more.theme ?? null,
        more.budget ?? null,
        more.drawAt ?? day(3),
        more.revealAt ?? day(5),
        more.status ?? "OPEN",
        more.singleCycle ?? null,
        day(-10, at),
      ],
    );
  const join = (
    name: string,
    userId: string,
    at: number,
    more: { recipient?: string; excluded?: string[]; tracks?: unknown } = {},
  ) =>
    db.query(
      `insert into gift_exchange_member (id, "exchangeId", "userId", "recipientId", "excludeIds", tracks, "createdAt")
       values ($1, $2, $3, $4, $5, $6, $7)`,
      [
        `${ex(world, name)}-${at}`,
        ex(world, name),
        userId,
        more.recipient ?? null,
        more.excluded ?? null,
        more.tracks === undefined ? null : JSON.stringify(more.tracks),
        day(-9, at),
      ],
    );
  await exchange("open", 1, member, { theme: "snow ❄", budget: 100 });
  await join("open", member, 1, { excluded: [other] });
  await join("open", other, 2, { excluded: [] });
  await join("open", extra(world), 3);
  await exchange("tape", 2, other, { kind: "MIXTAPE" });
  await join("tape", other, 1, { tracks: [track(1)] });
  await join("tape", member, 2);
  await exchange("over", 3, other, { budget: 50, drawAt: day(-1) });
  await join("over", other, 1);
  const drawn = [
    [member, other],
    [other, admin],
    [admin, member],
  ] as const;
  for (const [name, at, revealAt] of [
    ["drawn", 4, day(5)],
    ["shown", 5, day(-1)],
  ] as const) {
    await exchange(name, at, member, {
      budget: 500,
      status: "DRAWN",
      drawAt: day(-2),
      revealAt,
      singleCycle: true,
    });
    for (const [n, [giver, recipient]] of drawn.entries())
      await join(name, giver, n, { recipient });
  }
  await exchange("mixed", 6, other, {
    kind: "MIXTAPE",
    status: "DRAWN",
    drawAt: day(-2),
  });
  await join("mixed", member, 1, { recipient: other, tracks: [track(2)] });
  await join("mixed", other, 2, { recipient: member, tracks: [track(3), track(4)] });
  await join("mixed", admin, 3);
  await exchange("gone", 7, member, { status: "CANCELLED", budget: 10 });
  await join("gone", member, 1);
  // Five open: no sixth.
  for (let n = 0; n < 5; n += 1) await exchange(`many${n}`, 10 + n, admin);
}

const NAMES = ["open", "tape", "over", "drawn", "shown", "mixed", "gone", "many0", "nope"];
const at = (suffix: string, names = NAMES) => (world: World) =>
  names.map((name) => `/api/gift-exchanges/${ex(world, name)}${suffix}`);

const rows: Case["rows"] = (world) => [
  {
    text: `select id like $2 as planted, "organizerId", kind, title, theme, budget, status,
             "drawAt", "revealAt", seed, "singleCycle"
           from gift_exchange where "organizerId" = any($1) order by title, "organizerId"`,
    values: [Object.values(world.ids), `${world.ids.member}-ex-%`],
  },
  {
    text: `select e.title, m."userId", m."recipientId", m."excludeIds", m.tracks, m."giftedAt"
           from gift_exchange_member m join gift_exchange e on e.id = m."exchangeId"
           where e."organizerId" = any($1) order by e.title, m."userId"`,
    values: [Object.values(world.ids)],
  },
];

const written = (
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
): Case => ({ endpoint, paths, bodies, before: plant, rows });

const valid = {
  kind: "GIFT",
  title: "  New one  ",
  budget: 100,
  drawAt: day(2).toISOString(),
  revealAt: day(4).toISOString(),
};
const NEW: unknown[] = [
  valid,
  { ...valid, kind: "MIXTAPE", budget: 10, theme: " autumn " },
  { ...valid, kind: "MIXTAPE", budget: undefined, theme: "" },
  { ...valid, budget: undefined },
  { ...valid, budget: 9 },
  { ...valid, budget: 10_001 },
  { ...valid, budget: "100" },
  { ...valid, budget: null },
  { ...valid, kind: "gift" },
  { ...valid, title: "  ab " },
  { ...valid, title: "x".repeat(81) },
  { ...valid, theme: "x".repeat(81) },
  { ...valid, revealAt: valid.drawAt },
  { ...valid, drawAt: day(0, 60_000).toISOString() },
  { ...valid, drawAt: day(121).toISOString(), revealAt: day(122).toISOString() },
  { ...valid, drawAt: valid.drawAt.replace("Z", "+00:00") },
  { ...valid, drawAt: valid.drawAt.slice(0, 16) + "Z" },
  { ...valid, drawAt: valid.drawAt.slice(0, 19) + "Z" },
  { ...valid, drawAt: valid.drawAt.slice(0, 19) + ".123456Z" },
  { ...valid, drawAt: "2027-02-29T00:00:00Z" },
  { ...valid, drawAt: 5 },
  { ...valid, extra: true },
  {},
  [],
  "{",
];

const SETTINGS = (world: World): unknown[] => {
  const handle = `xX_${extra(world).slice(-30)}`;
  return [
    { excludeHandles: [handle, `@${handle}`, "  nobody-at-all "] },
    { excludeHandles: [world.seeded.exchangeOwn, world.seeded.exchangeOther] },
    { excludeHandles: [] },
    { excludeHandles: [""] },
    { excludeHandles: Array(11).fill("a") },
    { excludeHandles: null },
    { tracks: [] },
    { tracks: [{ ...track(5), extra: 1, albumArt: undefined }] },
    { tracks: [track(6), track(7)], excludeHandles: [handle] },
    { tracks: [{ ...track(5), id: "short" }] },
    { tracks: [{ ...track(5), id: "has space 123" }] },
    { tracks: [{ ...track(5), title: " " }] },
    { tracks: [{ ...track(5), albumArt: "http://i.scdn.co/a" }] },
    { tracks: [{ ...track(5), previewUrl: "https://evil.example/a" }] },
    { tracks: [{ ...track(5), previewUrl: "not a url" }] },
    { tracks: Array(11).fill(track(5)) },
    { tracks: {} },
    {},
    [],
  ];
};

export const exchanges: Domain = {
  name: "exchanges",
  async seed(world) {
    await plant(world);
    const { rows: found } = await world.db.query(
      'select id, handle from "user" where id = any($1)',
      [[world.ids.member, world.ids.other]],
    );
    const handle = (id: string) =>
      String(found.find((row) => row.id === id)?.handle ?? "none");
    return {
      exchangeOwn: handle(world.ids.member),
      exchangeOther: handle(world.ids.other),
    };
  },
  cases: [
    { endpoint: "GET /api/gift-exchanges", paths: ["/api/gift-exchanges"] },
    { endpoint: "GET /api/gift-exchanges/$id", paths: at("") },
    written("POST /api/gift-exchanges", ["/api/gift-exchanges"], NEW),
    written("DELETE /api/gift-exchanges/$id", at("", ["open", "tape", "drawn", "nope"])),
    written("POST /api/gift-exchanges/$id/join", at("/join", ["tape", "open", "over", "drawn", "nope"])),
    written("DELETE /api/gift-exchanges/$id/join", at("/join", ["open", "tape", "over", "gone", "nope"])),
    written(
      "PUT /api/gift-exchanges/$id/me",
      at("/me", ["open", "tape", "over", "nope"]),
      SETTINGS,
    ),
  ],
};
