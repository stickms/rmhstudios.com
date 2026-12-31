import type { Domain } from "./cases";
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
  ],
};
