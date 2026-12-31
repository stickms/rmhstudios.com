/**
 * What the API in Rust (web-rs/crates/api, docs/rust-api.md) has a copy of is the site's own. That the two answer the
 * same is testing/integration/rust-api.test.ts's to prove, against running servers; this needs none.
 */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { CLOUDFLARE_RANGES } from "@/lib/api/cloudflare-ranges";
import { MONO_FONT_IDS, TEXT_FONT_IDS } from "@/lib/appearance/fonts";
import {
  MOD_ACTIONS_BY_GROUP,
  PUBLIC_MOD_ACTIONS,
} from "@/lib/communities/modlog";
import { MEMBER_FEATURES } from "@/lib/entitlements/features";
import { MAX_THEME_MARKS } from "@/lib/competitive/jam-themes";
import { MADE_KINDS } from "@/lib/profile/made";
import { REQUEST_STATUSES } from "@/lib/requests/status";
import { ERROR_CODES } from "@/lib/errors/codes";
import {
  AWARD_CATALOG,
  AWARD_ENTITY_TYPES,
} from "@/lib/awards/catalog";
import { FIRST_WEEK_STEPS } from "@/lib/quests/onboarding";
import { RANKED_GAMES } from "@/lib/ranked/elo";
import { SKILLS } from "@/lib/profile/skills";
import { ADVENT_COINS, ADVENT_DOORS } from "@/lib/gifting/advent";
import { HANDICAP_HOOKS, HANDICAP_PARAM } from "@/lib/ranked/handicap";
import { SIDEBAR_ARRANGEABLE_IDS } from "@/lib/home-widgets";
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
  it("files and shows a community's log as the site does", () => {
    const file = "endpoints/communities_mod.rs";
    expect(list(file, "CONTENT_ACTIONS")).toEqual([
      ...MOD_ACTIONS_BY_GROUP.content,
    ]);
    expect(list(file, "MEMBER_ACTIONS")).toEqual([
      ...MOD_ACTIONS_BY_GROUP.members,
    ]);
    expect(list(file, "SETTING_ACTIONS")).toEqual([
      ...MOD_ACTIONS_BY_GROUP.settings,
    ]);
    expect(list(file, "PUBLIC_ACTIONS")).toEqual([...PUBLIC_MOD_ACTIONS]);
  });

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

  it("takes the same awards, doors and head starts", () => {
    expect(list("endpoints/awards.rs", "AWARD_ENTITY_TYPES")).toEqual([
      ...AWARD_ENTITY_TYPES,
    ]);
    expect(rust("endpoints/gifting.rs")).toContain(
      `const ADVENT_DOORS: i64 = ${ADVENT_DOORS};\nconst ADVENT_COINS: i64 = ${ADVENT_COINS};`,
    );
    const hooks = Object.entries(HANDICAP_HOOKS).map(
      ([game, { href }]) => `("${game}", "${href}")`,
    );
    expect(rust("endpoints/friendly.rs")).toContain(
      `[(&str, &str); ${hooks.length}] = [${hooks.join(", ")}];`,
    );
    expect(rust("endpoints/friendly.rs")).toContain(`?${HANDICAP_PARAM}=`);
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

  it("knows the same perks", () => {
    const perks = /const PERK_KEYS: PerkKey\[\] = \[([^\]]*)\]/.exec(
      read("lib/creator/tiers.server.ts"),
    )![1]!;
    expect(list("endpoints/creator.rs", "PERKS")).toEqual(
      [...perks.matchAll(/'([^']*)'/g)].map((match) => match[1]),
    );
  });

  it("knows the same kinds of work, request statuses and theme marks", () => {
    expect(list("profile_modules.rs", "MADE")).toEqual([...MADE_KINDS]);
    expect(list("endpoints/requests.rs", "STATUSES")).toEqual([
      ...REQUEST_STATUSES,
    ]);
    expect(rust("endpoints/jams.rs")).toContain(
      `const MOST_MARKS: usize = ${MAX_THEME_MARKS};`,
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
        // "You are banned from this community", "could not be posted" and "join the community" are sentences.
        if (table !== "this" && table !== "could" && table !== "the" && table !== "unnest" && !tables.has(table!))
          expect(code, `${file}: ${table} is no table`).toMatch(
            new RegExp(`\\b${table} as \\(|lateral|"${table}" as`),
          );
  });

  it("gives the site's awards at the site's prices", () => {
    const awards = [
      ...rust("endpoints/awards.rs").matchAll(
        /\("(\w+)", "(\w+)", "((?:\\u\{[0-9a-f]+\})+)", (\d+), (\d+)\)/g,
      ),
    ].map(([, id, name, emoji, price, share]) => ({
      id,
      name,
      emoji: emoji!.replace(/\\u\{([0-9a-f]+)\}/g, (_, hex) =>
        String.fromCodePoint(parseInt(hex, 16)),
      ),
      priceCoins: Number(price),
      recipientShareBps: Number(share),
    }));
    expect(awards).toEqual(AWARD_CATALOG);
  });

  it("walks a new member through the site's first week", () => {
    const code = rust("endpoints/profile_extras.rs");
    for (const step of FIRST_WEEK_STEPS)
      for (const text of [step.id, step.title, step.description, step.href])
        expect(code).toContain(`"${text}"`);
    const site = read("lib/onboarding.server.ts");
    for (const [, itemId, kind] of site.matchAll(
      /itemId: '([^']+)', kind: '([^']+)'/g,
    ))
      expect(code).toContain(`("${itemId}", "${kind}")`);
    const reward = /FIRST_WEEK_GRADUATION_REWARD = (\d+)/.exec(site)![1];
    expect(code).toContain(`const GRADUATION_REWARD: i64 = ${reward};`);
  });

  it("knows the site's ranked games and skills", () => {
    expect(list("endpoints/friendly.rs", "RANKED_GAMES")).toEqual(
      RANKED_GAMES.map((game) => game.id),
    );
    expect(list("endpoints/profile_extras.rs", "SKILLS")).toEqual(
      SKILLS.map((skill) => skill.id),
    );
  });
});
