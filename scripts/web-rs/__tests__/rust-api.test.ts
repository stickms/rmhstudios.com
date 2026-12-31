/**
 * What the API in Rust (web-rs/crates/api, docs/rust-api.md) has a copy of is the site's own. That the two answer the
 * same is testing/integration/rust-api.test.ts's to prove, against running servers; this needs none.
 */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { CLOUDFLARE_RANGES } from "@/lib/api/cloudflare-ranges";
import { MONO_FONT_IDS, TEXT_FONT_IDS } from "@/lib/appearance/fonts";
import { MEMBER_FEATURES } from "@/lib/entitlements/features";
import { ERROR_CODES } from "@/lib/errors/codes";
import { FILTER_KINDS, SECURITY_EVENT_KINDS } from "@/lib/auth/security-log";
import { NOTIFY_CATEGORIES } from "@/lib/notify/categories";
import { SIDEBAR_ARRANGEABLE_IDS, WIDGET_KINDS } from "@/lib/home-widgets";
import { RATE_LIMIT_POLICIES } from "@/lib/rate-limit";
import { HIDDEN_ID_CAP } from "@/lib/game/leaderboard-privacy";
import { RANK_CANDIDATE_CAP } from "@/lib/ranking/rank-page";
import { COMMENT_PAGE_SIZE } from "@/lib/predictions/comment-cursor";
import {
  BUNDLE_DISCOUNT_PCT,
  BUNDLE_SIZE,
  DAILY_FEATURED_COUNT,
} from "@/lib/shop/daily-shop";
import { LOADOUT_MAX_PRESETS } from "@/lib/shop/loadouts";
import { THEME_DERIVATION_VERSION, THEME_VAR_NAMES } from "@/lib/themes/tokens";
import { INSTRUMENTS } from "../../../features/rmexchange/engine/instruments";

const ROOT = join(import.meta.dirname, "../../..");
const API = join(ROOT, "web-rs/crates/api/src");
const read = (file: string) => readFileSync(join(ROOT, file), "utf8");
const rust = (file: string) => readFileSync(join(API, file), "utf8");
const sources = readdirSync(API, { recursive: true, encoding: "utf8" })
  .filter((file) => file.endsWith(".rs"))
  .map((file) => ({
    file,
    // Without its comments, whose "from here" names no table.
    code: rust(file)
      .split(/#\[cfg\(test\)\]/)[0]!
      .replace(/^\s*\/\/.*$/gm, ""),
  }));

/** The strings of `const NAME: [&str; n] = [ … ];`. */
const list = (file: string, name: string) => {
  const body = new RegExp(
    `const ${name}: \\[&str; \\d+\\] =\\s*\\[([^\\]]*)\\]`,
  ).exec(rust(file))![1]!;
  return [...body.matchAll(/"([^"]*)"/g)].map((match) => match[1]);
};

describe("the API in Rust", () => {
  it("believes the same proxies", () => {
    expect(list("client_ip.rs", "CLOUDFLARE")).toEqual([...CLOUDFLARE_RANGES]);
  });

  it("opens each part of the site to the same plans", () => {
    const features = [
      ...rust("entitle.rs").matchAll(
        /Feature = Feature \{ id: "([\w-]+)", least: Tier::(\w+) \}/g,
      ),
    ];
    expect(
      Object.fromEntries(
        features.map(([, id, tier]) => [id, tier!.toLowerCase()]),
      ),
    ).toEqual(
      Object.fromEntries(
        MEMBER_FEATURES.map((feature) => [feature.id, feature.minTier]),
      ),
    );
  });

  it("counts requests in the same buckets, by the same script", () => {
    const limits = [
      ...rust("limit.rs").matchAll(
        /pub const \w+: Limit = Limit::a_minute\("(\w+)", (\d+)\.0\);/g,
      ),
    ];
    expect(
      Object.fromEntries(
        limits.map(([, name, limit]) => [
          name,
          { limit: Number(limit), windowMs: 60_000 },
        ]),
      ),
    ).toEqual(RATE_LIMIT_POLICIES);
    const script = /const RATE_LIMIT_LUA = `([^`]+)`/.exec(
      read("lib/redis.server.ts"),
    )![1]!;
    expect(rust("redis.rs")).toContain(`const LIMIT: &str = "${script}";`);
  });

  it("refuses with the sentences and statuses of the site", () => {
    const codes = ERROR_CODES as Record<string, { http: number; text: string }>;
    for (const { file, code } of sources)
      for (const [, status, name, text] of code.matchAll(
        /(?:Reply::code|Fail::thrown)\(\s*(\d+),\s*"(\w+)",\s*"((?:[^"\\]|\\.)*)"/g,
      )) {
        expect(codes[name!], `${file}: ${name}`).toBeDefined();
        if (!codes[name!]!.text.includes("{{"))
          expect(JSON.parse(`"${text}"`), `${file}: ${name}`).toBe(
            codes[name!]!.text,
          );
        expect(Number(status), `${file}: ${name}`).toBe(codes[name!]!.http);
      }
  });

  it("knows the same faces and places", () => {
    expect(list("endpoints/viewer.rs", "TEXT_FACES")).toEqual([
      ...TEXT_FONT_IDS,
    ]);
    expect(list("endpoints/viewer.rs", "MONO_FACES")).toEqual([
      ...MONO_FONT_IDS,
    ]);
    expect(list("endpoints/viewer.rs", "PLACES")).toEqual([
      ...SIDEBAR_ARRANGEABLE_IDS,
    ]);
  });

  it("names the same instruments on a trade card", () => {
    const source = rust("endpoints/post_extras.rs");
    const body =
      /const INSTRUMENTS: \[\(&str, &str\); \d+\] = \[([\s\S]*?)\];/.exec(
        source,
      )![1]!;
    expect(
      [...body.matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map((match) => [
        match[1],
        match[2],
      ]),
    ).toEqual(INSTRUMENTS.map((one) => [one.symbol, one.name]));
  });

  it("knows the same widgets, kinds of event and puzzles", () => {
    expect(list("endpoints/preferences.rs", "WIDGETS")).toEqual([
      ...WIDGET_KINDS,
    ]);
    expect(list("endpoints/preferences.rs", "CATEGORIES")).toEqual([
      ...NOTIFY_CATEGORIES,
    ]);
    const kinds = ["SIGN_INS", "METHODS", "ACCOUNT"].map((name) =>
      list("endpoints/settings.rs", name),
    );
    expect(kinds).toEqual([
      [...FILTER_KINDS["sign-ins"]],
      [...FILTER_KINDS.methods],
      [...FILTER_KINDS.account],
    ]);
    expect(kinds.flat().sort()).toEqual([...SECURITY_EVENT_KINDS].sort());
    const puzzles = /const PUZZLE_MODES = \[([^\]]*)\]/.exec(
      read("lib/quests/api/today.server.ts"),
    )![1]!;
    expect(list("endpoints/today.rs", "PUZZLE_MODES")).toEqual(
      [...puzzles.matchAll(/'([^']*)'/g)].map((match) => match[1]),
    );
  });

  it("stops at the same numbers", () => {
    const shop = rust("endpoints/shop.rs");
    expect(shop).toContain(`const FEATURED: usize = ${DAILY_FEATURED_COUNT};`);
    expect(shop).toContain(
      `Bundle { size: ${BUNDLE_SIZE}, discount_pct: ${BUNDLE_DISCOUNT_PCT} }`,
    );
    expect(shop).toContain(
      `const MOST_LOADOUTS: i64 = ${LOADOUT_MAX_PRESETS};`,
    );
    expect(rust("visible.rs")).toContain(
      `const MOST: usize = ${HIDDEN_ID_CAP};`,
    );
    expect(rust("ranking.rs")).toContain(
      `const MOST_RANKED: i64 = ${RANK_CANDIDATE_CAP};`,
    );
    expect(rust("endpoints/predictions.rs")).toContain(
      `const PAGE_SIZE: usize = ${COMMENT_PAGE_SIZE};`,
    );
    const pages = /const GALLERY_PAGE_SIZE = (\d+)/.exec(
      read("lib/rmhvibe/vibe.server.ts"),
    )![1];
    expect(rust("endpoints/creations.rs")).toContain(
      `const PAGES: usize = ${pages};`,
    );
  });

  it("derives a theme as the site does now", () => {
    const themes = rust("endpoints/themes.rs");
    expect(themes).toContain(
      `const DERIVATION: u32 = ${THEME_DERIVATION_VERSION};`,
    );
    expect(
      [...themes.matchAll(/\(\s*"(--site-[\w-]+)",/g)].map((match) => match[1]),
    ).toEqual(THEME_VAR_NAMES);
  });

  it("knows the same perks", () => {
    const perks = /const PERK_KEYS: PerkKey\[\] = \[([^\]]*)\]/.exec(
      read("lib/creator/tiers.server.ts"),
    )![1]!;
    expect(list("endpoints/creator.rs", "PERKS")).toEqual(
      [...perks.matchAll(/'([^']*)'/g)].map((match) => match[1]),
    );
  });

  it("asks the database for no table or cache key by a name that is not there", () => {
    const tables = new Set(
      readdirSync(join(ROOT, "lib/db/schema"))
        .filter((file) => file.endsWith(".ts"))
        .flatMap((file) =>
          [
            ...read(`lib/db/schema/${file}`).matchAll(/pgTable\(\s*'([^']+)'/g),
          ].map((match) => match[1]!),
        ),
    );
    for (const { file, code } of sources.filter((source) =>
      source.file.startsWith("endpoints/"),
    ))
      for (const [, table] of code.matchAll(
        /\b(?:from|join|(?<!do )update|insert into) "?([A-Za-z_]\w*)"?(?=[\s(])/g,
      ))
        if (!tables.has(table!))
          expect(code, `${file}: ${table} is no table`).toMatch(
            new RegExp(`\\b${table} as \\(|lateral|"${table}" as`),
          );
  });
});
