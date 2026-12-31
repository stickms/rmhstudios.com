/**
 * What the API in Rust (web-rs/crates/api, docs/rust-api.md) has a copy of is the site's own. That the two answer the
 * same is testing/integration/rust-api.test.ts's to prove, against running servers; this needs none.
 */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { CLOUDFLARE_RANGES } from "@/lib/api/cloudflare-ranges";
import { HUD_LIMITS } from "@/lib/tf2-hud/api-types";
import {
  ALLOWED_HUD_EXTENSIONS,
  FONT_EXTENSIONS,
  HUD_ROOT_FOLDERS,
  TEXT_EXTENSIONS,
} from "@/lib/tf2-hud/project/paths";
import { TF_CLASSES } from "@/lib/tf2-loadout/catalog-types";
import { MONO_FONT_IDS, TEXT_FONT_IDS } from "@/lib/appearance/fonts";
import { MEMBER_FEATURES } from "@/lib/entitlements/features";
import { ERROR_CODES } from "@/lib/errors/codes";
import { SIDEBAR_ARRANGEABLE_IDS } from "@/lib/home-widgets";
import { RATE_LIMIT_POLICIES } from "@/lib/rate-limit";
import { CURRENCY_CODES, currencyDigits } from "@/lib/rmhladder/offers";
import { WAGER_ELIGIBLE_GAMES } from "@/lib/wager/eligible-games";
import {
  ANNUAL_INTEREST_RATE,
  DEBT_CATEGORIES,
  DEBT_EPOCH_MS,
  GENERATE_AHEAD_ROWS,
  LEDGER_PAGE_SIZE,
} from "@/lib/kaikai-debt/debt";
import { DISTRIBUTION_EDGES } from "@/lib/kaikai-debt/stats";
import { STATE_NAMES } from "@/lib/elections/states";
import { HIDDEN_ID_CAP } from "@/lib/game/leaderboard-privacy";
import { RANK_CANDIDATE_CAP } from "@/lib/ranking/rank-page";
import { COMMENT_PAGE_SIZE } from "@/lib/predictions/comment-cursor";
import {
  BUNDLE_DISCOUNT_PCT,
  BUNDLE_SIZE,
  DAILY_FEATURED_COUNT,
} from "@/lib/shop/daily-shop";
import { LOADOUT_MAX_PRESETS } from "@/lib/shop/loadouts";
import { STATEMENT_CSV_MAX_ROWS } from "@/lib/economy/statement";
import { GIFT_MAX, GIFT_MIN } from "@/lib/gifting/coin-gift-limits";
import {
  EXCHANGE_MAX_EXCLUDES,
  EXCHANGE_MAX_MEMBERS,
  MIXTAPE_MAX_TRACKS,
} from "@/lib/gifting/exchange";
import { SCHEDULED_GIFT_MAX_PENDING } from "@/lib/gifting/scheduled-gift";
import { TRADABLE_KINDS } from "@/lib/market/tradable";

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

  it("knows the same election markets and states", () => {
    const resolvers = [
      ...read("lib/elections/markets.ts").matchAll(/_RESOLVER = '([^']+)'/g),
    ].map((match) => match[1]);
    expect(list("endpoints/elections.rs", "MARKET_KEYS").sort()).toEqual(
      resolvers.sort(),
    );
    expect(list("endpoints/elections.rs", "STATES").sort()).toEqual(
      Object.keys(STATE_NAMES).sort(),
    );
  });

  it("counts an offer's money in the same currencies", () => {
    const codes = list("endpoints/rmhladder_offers.rs", "CURRENCIES");
    expect(codes).toEqual([...CURRENCY_CODES]);
    const places = (digits: number) =>
      codes.filter((code) => currencyDigits(code!) === digits);
    expect(list("endpoints/rmhladder_reads.rs", "WHOLE")).toEqual(places(0));
    expect(list("endpoints/rmhladder_reads.rs", "THOUSANDTHS")).toEqual(
      places(3),
    );
    expect(places(2).length).toBe(
      codes.length - places(0).length - places(3).length,
    );
  });

  it("knows the games a match can be staked on", () => {
    const body = /const GAMES: [^=]*= \[([\s\S]*?)\n\];/.exec(
      rust("endpoints/wagers.rs"),
    )![1]!;
    const games = [...body.matchAll(/\("([^"]+)", "([^"]+)", (\w+)\)/g)].map(
      ([, id, title, authoritative]) => ({
        id,
        title,
        href: `/${id}`,
        authoritative: authoritative === "true",
      }),
    );
    expect(games).toEqual([...WAGER_ELIGIBLE_GAMES]);
  });

  it("keeps Kaikai's tab by the same numbers", () => {
    const code = rust("endpoints/kaikai.rs");
    const constant = (name: string) =>
      new RegExp(`const ${name}: [^=]*= ([^;]*);`).exec(code)![1]!;
    const number = (name: string) =>
      Number(constant(name).replace(/^At\(|\)$|_/g, ""));
    expect([
      number("EPOCH"),
      number("RATE"),
      number("PAGE"),
      number("AHEAD"),
    ]).toEqual([
      DEBT_EPOCH_MS,
      ANNUAL_INTEREST_RATE,
      LEDGER_PAGE_SIZE,
      GENERATE_AHEAD_ROWS,
    ]);
    expect(list("endpoints/kaikai.rs", "CATEGORIES")).toEqual([
      ...DEBT_CATEGORIES,
    ]);
    expect([...constant("EDGES").matchAll(/[\d.e]+/g)].map(Number)).toEqual([
      ...DISTRIBUTION_EDGES,
    ]);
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

  it("holds a HUD, a loadout and a webhook to the same lists", () => {
    const huds = "endpoints/tf2_hud.rs";
    expect(list(huds, "ROOT_FOLDERS")).toEqual([...HUD_ROOT_FOLDERS]);
    expect(
      [
        ...list(huds, "TEXT_EXTENSIONS"),
        ...list(huds, "IMAGE_EXTENSIONS"),
        ...list(huds, "FONT_EXTENSIONS"),
        ...list(huds, "SOUND_EXTENSIONS"),
      ].sort(),
    ).toEqual([...ALLOWED_HUD_EXTENSIONS].sort());
    expect(list(huds, "TEXT_EXTENSIONS")).toEqual([...TEXT_EXTENSIONS]);
    expect(list(huds, "FONT_EXTENSIONS")).toEqual([...FONT_EXTENSIONS]);
    for (const [name, limit] of [
      ["MAX_FILES: usize", HUD_LIMITS.maxFiles],
      ["MAX_BLOB_BYTES: i64", "8 * MB"],
      ["MAX_TOTAL_BYTES: i64", "40 * MB"],
      ["MAX_HUDS: i64", HUD_LIMITS.maxHudsPerUser],
      ["MAX_TAGS: usize", HUD_LIMITS.maxTags],
      ["MAX_VERSIONS: i32", HUD_LIMITS.maxVersionsKept],
    ])
      expect(rust(huds)).toContain(`const ${name} = ${limit};`);
    expect([HUD_LIMITS.maxBlobBytes, HUD_LIMITS.maxTotalBytes]).toEqual([
      8 * 1024 * 1024,
      40 * 1024 * 1024,
    ]);
    expect(list("endpoints/tf2_loadout.rs", "CLASSES")).toEqual([
      ...TF_CLASSES,
    ]);
    const hosts = /const ALLOWED_HOSTS = new Set\(\[([^\]]*)\]\)/.exec(
      read("lib/discord/webhook.server.ts"),
    )![1]!;
    expect(list("endpoints/dunesday.rs", "HOSTS")).toEqual(
      [...hosts.matchAll(/'([^']*)'/g)].map((match) => match[1]),
    );
  });
});

describe("the shop's and the gifts' endpoints in Rust", () => {
  it("stops at the same numbers", () => {
    const has = (file: string, text: string) =>
      expect(rust(file), `${file}: ${text}`).toContain(text);
    has(
      "endpoints/gifting.rs",
      `const MOST_PENDING: i64 = ${SCHEDULED_GIFT_MAX_PENDING};`,
    );
    has(
      "endpoints/exchanges.rs",
      `const MOST_MEMBERS: i64 = ${EXCHANGE_MAX_MEMBERS};`,
    );
    has(
      "endpoints/exchanges.rs",
      `const MOST_EXCLUDES: usize = ${EXCHANGE_MAX_EXCLUDES};`,
    );
    has(
      "endpoints/exchanges.rs",
      `const MOST_TRACKS: usize = ${MIXTAPE_MAX_TRACKS};`,
    );
    has("endpoints/exchanges.rs", `valid::integer(${GIFT_MIN}..=10_000)`);
    expect(GIFT_MAX).toBe(10_000);
    has("endpoints/coins.rs", "const MOST_ROWS: i64 = 20_000;");
    expect(STATEMENT_CSV_MAX_ROWS).toBe(20_000);
    has(
      "endpoints/locker.rs",
      `const MOST_LOADOUTS: i64 = ${LOADOUT_MAX_PRESETS};`,
    );
    const kinds = [...TRADABLE_KINDS].map((kind) => `"${kind}"`).join(" | ");
    has("endpoints/locker.rs", `matches!(text("kind"), ${kinds})`);
    // Its module reads the database, so its text is read.
    const prices = /GIFT_PRICES[^=]*= \{([^}]*)\}/.exec(
      read("lib/gifting/gift.server.ts"),
    )![1]!;
    for (const [, tier, price] of prices.matchAll(/(\w+): (\d+)/g))
      has("endpoints/gifting.rs", `${tier}: ${price}`);
  });
});
