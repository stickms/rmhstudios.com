import type { Domain, World } from "./cases";
import { insert } from "./insert";

const now = {
  radius: 8,
  accentFg: "#042a41",
  accent: "#6CC9ff",
  border: "#2b3d59",
  textMuted: "#c4d2ea",
  text: "#f4f8ff",
  glintStrength: 0.5,
  tintAlpha: 0.08,
  tint: "#ffffff",
  glow3: "#34d0bc",
  glow2: "#aa6cff",
  glow1: "#568cff",
  canvasBase: "#0d1b2e",
  v: 2,
};
const first = {
  v: 1,
  bg: "#101418",
  surface: "#2A3038",
  surfaceHover: "#333a44",
  text: "#ffffff",
  textMuted: "#cccccc",
  border: "#444444",
  accent: "#ff7a45",
  accentFg: "#000000",
  radius: 12,
};
/** What a theme may hold: as now, as at first, and all that can be wrong with either, which is drawn as the default. */
const kept: unknown[] = [
  now,
  { ...now, canvasBase: "#fafafa", tintAlpha: 0.65 },
  { ...now, tintAlpha: 0.3 },
  { ...now, tintAlpha: 0.31 },
  { ...now, tintAlpha: 0.039 },
  { ...now, glintStrength: 1.01 },
  { ...now, glintStrength: 1 },
  { ...now, radius: 32 },
  { ...now, radius: 33 },
  { ...now, radius: 1.5 },
  { ...now, more: 1 },
  { ...now, text: "#fff" },
  { ...now, text: "red; }" },
  { ...now, text: "#ffffff\n" },
  { ...now, v: "2" },
  { ...now, glow2: undefined },
  first,
  { ...first, bg: "#ffffff", surface: "#000000" },
  { ...first, bg: "#bcbcbc", surface: "#eeeeee" },
  { ...first, bg: "#bbbbbb", surface: "#111111", accent: "#010203" },
  { ...first, surface: "#101418" },
  { ...first, surfaceHover: "none" },
  { ...first, radius: -1 },
  { ...first, v: 2 },
  [],
  7,
  "x",
  {},
];

/** The themes that the writes change: the admin's, who has a plan, and one of the member's. */
const written = ({ ids }: World) => {
  const at = (name: string) => `${ids.member}-themew-${name}`;
  const row = (
    name: string,
    status: string,
    tokens: unknown,
    authorId = ids.admin,
  ) => ({
    id: at(name),
    authorId,
    name,
    tokens,
    status,
    priceCoins: status === "DRAFT" ? null : 300,
    updatedAt: "2026-01-02T03:04:05.678Z",
    createdAt: "2026-01-01T00:00:00.000Z",
  });
  // A grey on a grey, around the ratios that the gate asks for.
  const grey = (text: string) => ({
    ...now,
    canvasBase: "#000000",
    glow1: "#000000",
    glow2: "#000000",
    glow3: "#000000",
    tint: "#000000",
    text,
    textMuted: text,
  });
  return [
    row("draft", "DRAFT", now),
    row("first", "DRAFT", first),
    row("broken", "DRAFT", { ...now, radius: 99 }),
    row("dim", "DRAFT", grey("#747474")),
    row("enough", "DRAFT", grey("#757575")),
    row("shown", "PUBLISHED", now),
    row("delisted", "DELISTED", now),
    row("theirs", "DRAFT", now, ids.member),
  ];
};
const names = [
  "draft",
  "first",
  "broken",
  "dim",
  "enough",
  "shown",
  "delisted",
  "theirs",
  "none",
];
const each =
  (tail: string) =>
  ({ ids }: World) =>
    names.map((name) => `/api/themes/${ids.member}-themew-${name}${tail}`);
const putBack = async (world: World) => {
  await world.db.query(
    `delete from user_theme where id like $1 or name like 'made%'`,
    [`${world.ids.member}-themew-%`],
  );
  await insert(world.db, "user_theme", written(world));
};
const rows = ({ ids }: World) => [
  {
    text: `select id, "authorId", name, tokens, status::text, "priceCoins", sales, "createdAt", "updatedAt"
      from user_theme where id like $1 or name like 'made%' order by name, id`,
    values: [`${ids.member}-themew-%`],
  },
];

export const themes: Domain = {
  name: "themes",
  async seed({ db, ids }) {
    const { member, other, admin } = ids;
    const at = (name: string | number) => `${member}-theme${name}`;
    const day = (n: number) => new Date(Date.UTC(2026, 0, 1 + n)).toISOString();
    await insert(
      db,
      "user_theme",
      kept.map((tokens, n) => ({
        id: at(n),
        authorId: n % 2 ? member : other,
        name: `Thème "${n}"`,
        tokens,
        status: n === 6 ? "DELISTED" : n === 7 ? "DRAFT" : "PUBLISHED",
        priceCoins: n % 5 ? n * 10 : null,
        // Several of one place, by either order. They come before what earlier runs left.
        sales: 1_000_000 + Math.floor(n / 3),
        createdAt: day(Math.floor(n / 4)),
        updatedAt: day(-n),
      })),
    );
    // More than a page.
    await insert(
      db,
      "user_theme",
      Array.from({ length: 45 }, (_, n) => ({
        id: at(`more${n}`),
        authorId: admin,
        name: `More ${n}`,
        tokens: now,
        status: "PUBLISHED",
        sales: n,
        createdAt: new Date().toISOString(),
        updatedAt: day(0),
      })),
    );
    const owns = (userId: string, items: [string, string][]) =>
      insert(
        db,
        "user_inventory",
        items.map(([itemId, kind]) => ({
          id: `${userId}-${itemId}`.slice(0, 100),
          userId,
          itemId,
          kind,
        })),
      );
    await owns(member, [
      ["site.neon", "SITE_THEME"],
      ["site.gone", "SITE_THEME"],
      ["user:site.latte", "SITE_THEME"],
      [`user:${at(0)}`, "THEME"],
      [`user:${at(6)}`, "THEME"],
      [`user:${at(10)}`, "THEME"],
      [`user:${at("none")}`, "THEME"],
      ["user:", "THEME"],
      ["theme.nebula", "THEME"],
      [`user:${at(2)}`, "BADGE"],
    ]);
    await owns(other, [["site.aurora", "SITE_THEME"]]);
    await owns(admin, [[`user:${at(1)}`, "THEME"]]);
    await insert(db, "gift_membership", [
      {
        id: at("plan"),
        userId: admin,
        tier: "starter",
        expiresAt: "2099-01-01T00:00:00.000Z",
      },
    ]);
    await putBack({ db, ids, seeded: {} });
    return {};
  },
  cases: [
    { endpoint: "GET /api/themes", paths: ["/api/themes"] },
    { endpoint: "GET /api/themes/owned", paths: ["/api/themes/owned"] },
    {
      endpoint: "GET /api/themes/shop",
      // The answer is kept by its address: `v` is new with each run.
      paths: ({ ids }) =>
        [
          "",
          "sort=new",
          "sort=top",
          "sort=x",
          "sort=new&sort=top",
          "sort=top&sort=new",
          "sort=",
        ].map((query) => `/api/themes/shop?${query}&v=${ids.member}`),
    },
    { endpoint: "GET /api/themes/$id", before: putBack, paths: each("") },
    {
      endpoint: "GET /api/themes/$id/applied",
      before: putBack,
      paths: (world) => [
        ...each("/applied")(world),
        ...kept.map(
          (_, n) => `/api/themes/${world.ids.member}-theme${n}/applied`,
        ),
        ...["aurora", "ember", "lagoon", "neon", "latte", "gone"].map(
          (id) => `/api/themes/official:${id}/applied`,
        ),
      ],
    },
    {
      endpoint: "POST /api/themes",
      paths: ["/api/themes"],
      before: putBack,
      rows,
      bodies: [
        { name: "  made é  ", tokens: now },
        { name: "made", tokens: { ...now, canvasBase: "#fafafa" } },
        { name: "made", tokens: first },
        { name: "made", tokens: { ...now, more: 1 } },
        { name: "made", tokens: { ...now, tintAlpha: 0.31 } },
        { name: "  ", tokens: now },
        { name: "made".padEnd(41, "x"), tokens: now },
        { name: "made" },
        {},
        [],
      ],
    },
    {
      endpoint: "PUT /api/themes/$id",
      paths: each(""),
      before: putBack,
      rows,
      bodies: [
        {},
        { name: "made new", more: 1 },
        { tokens: { ...now, radius: 3 } },
        { name: "made both", tokens: now },
        { tokens: first },
        { name: null },
      ],
    },
    {
      endpoint: "DELETE /api/themes/$id",
      paths: each(""),
      before: putBack,
      rows,
      bodies: [""],
    },
    {
      endpoint: "POST /api/themes/$id/publish",
      paths: each("/publish"),
      before: putBack,
      rows,
      bodies: [
        { priceCoins: 200 },
        { priceCoins: 5000 },
        { priceCoins: 199 },
        { priceCoins: 5001 },
        { priceCoins: 300.5 },
        { priceCoins: "300" },
        {},
      ],
    },
  ],
};
