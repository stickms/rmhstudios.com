/**
 * What the API in Rust (web-rs/crates/api, docs/rust-api.md) has a copy of is the site's own. That the two answer the
 * same is testing/integration/rust-api.test.ts's to prove, against running servers; this needs none.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { RESERVED_HANDLES } from '@/lib/handle';
import { REPORT_ENTITY_TYPES, REPORT_REASONS } from '@/lib/moderation/report-constants';
import { SECURITY_REPORT_STATUSES } from '@/lib/security-report-schema';
import { CLOUDFLARE_RANGES } from '@/lib/api/cloudflare-ranges';
import { MONO_FONT_IDS, TEXT_FONT_IDS } from '@/lib/appearance/fonts';
import { MEMBER_FEATURES } from '@/lib/entitlements/features';
import { SHAPES } from '@/lib/lights-out/shapes';
import { PLAY_STATUSES } from '@/lib/arcade/backlog';
import { DAILY_MODES } from '@/lib/daily-puzzles/following-schema';
import { AI_PUZZLE_MODES } from '@/lib/daily-puzzles/generate-core';
import { ERROR_CODES } from '@/lib/errors/codes';
import { SLICE_IT_VERSION } from '@/lib/game/replay-meta';
import { FILTER_KINDS, SECURITY_EVENT_KINDS } from '@/lib/auth/security-log';
import { NOTIFY_CATEGORIES } from '@/lib/notify/categories';
import { SIDEBAR_ARRANGEABLE_IDS, WIDGET_KINDS } from '@/lib/home-widgets';
import { RATE_LIMIT_POLICIES } from '@/lib/rate-limit';
import { FIELDS } from '@/lib/rmh-research/scholar/fields';
import { SOURCE_IDS } from '@/lib/rmh-research/scholar/sources';
import { HIDDEN_ID_CAP } from '@/lib/game/leaderboard-privacy';
import { RANK_CANDIDATE_CAP } from '@/lib/ranking/rank-page';
import { COMMENT_PAGE_SIZE } from '@/lib/predictions/comment-cursor';
import { BUNDLE_DISCOUNT_PCT, BUNDLE_SIZE, DAILY_FEATURED_COUNT } from '@/lib/shop/daily-shop';
import { LOADOUT_MAX_PRESETS } from '@/lib/shop/loadouts';
import { MAX_RECIPES } from '@/lib/developer/recipes';
import { CALC_GRAPH_LIMIT } from '@/lib/rmhcalculator/graphs-schema';
import { MAX_FOLDERS_PER_MEMBER } from '@/lib/study/folders';
import { MAX_TEST_POINTS, TEST_KINDS } from '@/lib/study/practice-test';
import { LEECH_RESET } from '@/lib/study/queue';
import { MAX_NOTEBOOKS, MAX_PLANS } from '@/lib/tools/schemas';
import { THEME_DERIVATION_VERSION, THEME_VAR_NAMES } from '@/lib/themes/tokens';
import { variantKeysFor } from '@/lib/media/ingest.server';
import { PRONUNCIATION_PREFIX } from '@/lib/profile/plus.server';
import { FEED_IMAGE_PREFIX } from '@/lib/storage/keys';
import { CARD_SOUND_PREFIX } from '@/lib/study/card-sound';
import { INSTRUMENTS } from '../../../features/rmexchange/engine/instruments';
import { domains } from '../../../testing/integration/rust-api/all';
import { endpointsIn, rustEndpoints, unproven } from '../api-endpoints.mjs';
import { areaFile, areaFiles } from '../crates.mjs';

// The media modules below open a database as they load; nothing here asks it anything.
vi.mock('@/lib/db.server', () => ({ db: {}, dbRead: {} }));

const ROOT = join(import.meta.dirname, '../../..');
const API = join(ROOT, 'web-rs/crates/api/src');
const read = (file: string) => readFileSync(join(ROOT, file), 'utf8');
/** A file of the API's own crate, or `endpoints/x.rs`, whichever area has it. */
const rust = (file: string) =>
  file.startsWith('endpoints/')
    ? read(areaFile('endpoints', file.slice('endpoints/'.length)))
    : readFileSync(join(API, file), 'utf8');
const sources = [
  ...readdirSync(API, { recursive: true, encoding: 'utf8' }).filter((file) => file.endsWith('.rs')),
  // An area's lib.rs lists its modules and has no code.
  ...areaFiles('endpoints')
    .filter(({ name }) => name !== 'lib.rs')
    .map(({ name }) => `endpoints/${name}`),
].map((file) => ({
    file,
    // Without its comments, whose "from here" names no table.
    code: rust(file)
      .split(/#\[cfg\(test\)\]/)[0]!
      .replace(/^\s*\/\/.*$/gm, ''),
}));

/** The strings of `const NAME: [&str; n] = [ … ];`. */
const list = (file: string, name: string) => {
  const body = new RegExp(`const ${name}: \\[&str; \\d+\\] =\\s*\\[([^\\]]*)\\]`).exec(rust(file))![1]!;
  return [...body.matchAll(/"([^"]*)"/g)].map((match) => match[1]);
};

/** The files that ask the database on an endpoint's behalf. */
const ASKS = /^(endpoints\/|(featured|music_boards)\.rs$)/;

describe('the API in Rust', () => {
  it('has a case for each endpoint that is not left to Node, and none for one it has not', () => {
    const endpoints = rustEndpoints().filter((name) => !name.endsWith('/stream'));
    const covered = new Set(domains.flatMap((domain) => domain.cases).map((one) => one.endpoint));
    const left = new Set(unproven());
    expect([...left].filter((name) => !endpoints.includes(name))).toEqual([]);
    expect(endpoints.filter((name) => !covered.has(name) && !left.has(name))).toEqual([]);
    expect([...covered].filter((name) => !endpoints.includes(name))).toEqual([]);
  });

  it('is read from its source however an endpoint is registered', () => {
    const source = `
      let marks = "/api/marks";
      fn passing(path: &'static str) -> Endpoint { exchange(Method::GET, path, access) }
      endpoint(Method::GET, "/api/a", a), endpoint::<Body>(Method::PUT, marks, b),
      v1(
          Method::POST,
          "/api/v1/c",
      ), exchange(Method::DELETE, "/api/v1/d", x), passing("/api/v1/e", x), of_symbol("/api/v1/f", x)`;
    expect(endpointsIn(source).toSorted()).toEqual(
      ['GET /api/a', 'PUT /api/marks', 'POST /api/v1/c', 'DELETE /api/v1/d', 'GET /api/v1/e', 'GET /api/v1/f'].toSorted(),
    );
  });

  it('believes the same proxies', () => {
    expect(list('client_ip.rs', 'CLOUDFLARE')).toEqual([...CLOUDFLARE_RANGES]);
  });

  it('knows the same daily games and play statuses', () => {
    expect(list('endpoints/daily_puzzles.rs', 'MODES')).toEqual([...DAILY_MODES]);
    expect(list('endpoints/daily_puzzles.rs', 'WRITTEN')).toEqual([...AI_PUZZLE_MODES]);
    expect(list('endpoints/arcade.rs', 'STATUSES')).toEqual([...PLAY_STATUSES]);
  });

  it('takes boards of the same shapes', () => {
    const source = rust('endpoints/lights_out.rs');
    const masks = [...source.matchAll(/^ {4}\("([^"]+)", &\[([^\]]*)\]\),$/gm)].map(([, label, rows]) => [
      label,
      [...rows!.matchAll(/"([#.]+)"/g)].map((row) => row[1]),
    ]);
    expect(masks).toEqual(
      SHAPES.flatMap((shape) =>
        shape.type === 'custom'
          ? [[shape.label, shape.mask.map((row) => row.map((cell) => (cell ? '#' : '.')).join(''))]]
          : [],
      ),
    );
    expect(/const TRIANGLES: \[i64; \d+\] = \[([^\]]*)\];/.exec(source)![1]!.split(',').map(Number)).toEqual(
      SHAPES.flatMap((shape) => (shape.type === 'triangle' ? [shape.size] : [])),
    );
  });

  it('opens each part of the site to the same plans', () => {
    const features = [...rust('entitle.rs').matchAll(/Feature = Feature \{ id: "([\w-]+)", least: Tier::(\w+) \}/g)];
    expect(Object.fromEntries(features.map(([, id, tier]) => [id, tier!.toLowerCase()]))).toEqual(
      Object.fromEntries(MEMBER_FEATURES.map((feature) => [feature.id, feature.minTier])),
    );
  });

  it('counts requests in the same buckets, by the same script', () => {
    const limits = [...rust('limit.rs').matchAll(/pub const \w+: Limit = Limit::a_minute\("(\w+)", (\d+)\.0\);/g)];
    expect(
      Object.fromEntries(limits.map(([, name, limit]) => [name, { limit: Number(limit), windowMs: 60_000 }])),
    ).toEqual(RATE_LIMIT_POLICIES);
    const script = /const RATE_LIMIT_LUA = `([^`]+)`/.exec(read('lib/redis.server.ts'))![1]!;
    expect(rust('redis.rs')).toContain(`const LIMIT: &str = "${script}";`);
  });

  it('refuses with the sentences and statuses of the site', () => {
    const codes = ERROR_CODES as Record<string, { http: number; text: string }>;
    for (const { file, code } of sources)
      for (const [, status, name, text] of code.matchAll(
        /(?:Reply::code|Fail::thrown)\(\s*(\d+),\s*"(\w+)",\s*"((?:[^"\\]|\\.)*)"/g,
      )) {
        // The market's own (lib/cards/trades.server.ts), which has no sentence of the site.
        if (name === 'NOT_AVAILABLE') continue;
        expect(codes[name!], `${file}: ${name}`).toBeDefined();
        if (!codes[name!]!.text.includes('{{'))
          expect(JSON.parse(`"${text}"`), `${file}: ${name}`).toBe(codes[name!]!.text);
        // A flashcard's sound says 415 of it (lib/study/card-sound.server.ts), a voice note the code's own 400.
        if (name === 'AUDIO_FORMAT_UNSUPPORTED' && status === '415') continue;
        expect(Number(status), `${file}: ${name}`).toBe(codes[name!]!.http);
      }
  });

  it('knows the same faces and places', () => {
    expect(list('endpoints/viewer.rs', 'TEXT_FACES')).toEqual([...TEXT_FONT_IDS]);
    expect(list('endpoints/viewer.rs', 'MONO_FACES')).toEqual([...MONO_FONT_IDS]);
    expect(list('endpoints/viewer.rs', 'PLACES')).toEqual([...SIDEBAR_ARRANGEABLE_IDS]);
  });

  it('names the same instruments on a trade card', () => {
    const source = rust('endpoints/post_extras.rs');
    const body = /const INSTRUMENTS: \[\(&str, &str\); \d+\] = \[([\s\S]*?)\];/.exec(source)![1]!;
    expect([...body.matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map((match) => [match[1], match[2]])).toEqual(
      INSTRUMENTS.map((one) => [one.symbol, one.name]),
    );
  });

  it('knows the same widgets, kinds of event and puzzles', () => {
    expect(list('endpoints/preferences.rs', 'WIDGETS')).toEqual([...WIDGET_KINDS]);
    expect(list('endpoints/preferences.rs', 'CATEGORIES')).toEqual([...NOTIFY_CATEGORIES]);
    const kinds = ['SIGN_INS', 'METHODS', 'ACCOUNT'].map((name) => list('endpoints/settings.rs', name));
    expect(kinds).toEqual([[...FILTER_KINDS['sign-ins']], [...FILTER_KINDS.methods], [...FILTER_KINDS.account]]);
    expect(kinds.flat().sort()).toEqual([...SECURITY_EVENT_KINDS].sort());
    const puzzles = /const PUZZLE_MODES = \[([^\]]*)\]/.exec(read('lib/quests/api/today.server.ts'))![1]!;
    expect(list('endpoints/today.rs', 'PUZZLE_MODES')).toEqual(
      [...puzzles.matchAll(/'([^']*)'/g)].map((match) => match[1]),
    );
  });

  it('stops at the same numbers', () => {
    const shop = rust('endpoints/shop.rs');
    expect(rust('featured.rs')).toContain(`const FEATURED: usize = ${DAILY_FEATURED_COUNT};`);
    expect(shop).toContain(`Bundle { size: ${BUNDLE_SIZE}, discount_pct: ${BUNDLE_DISCOUNT_PCT} }`);
    expect(shop).toContain(`const MOST_LOADOUTS: i64 = ${LOADOUT_MAX_PRESETS};`);
    expect(rust('visible.rs')).toContain(`const MOST: usize = ${HIDDEN_ID_CAP};`);
    expect(rust('ranking.rs')).toContain(`const MOST_RANKED: i64 = ${RANK_CANDIDATE_CAP};`);
    expect(rust('endpoints/predictions.rs')).toContain(`const PAGE_SIZE: usize = ${COMMENT_PAGE_SIZE};`);
    const pages = /const GALLERY_PAGE_SIZE = (\d+)/.exec(read('lib/rmhvibe/vibe.server.ts'))![1];
    expect(rust('endpoints/creations.rs')).toContain(`const PAGES: usize = ${pages};`);
  });

  it('derives a theme as the site does now', () => {
    const themes = rust('endpoints/themes.rs');
    expect(themes).toContain(`const DERIVATION: u32 = ${THEME_DERIVATION_VERSION};`);
    expect([...themes.matchAll(/\(\s*"(--site-[\w-]+)",/g)].map((match) => match[1])).toEqual(THEME_VAR_NAMES);
  });

  it('knows the same perks', () => {
    const perks = /const PERK_KEYS: PerkKey\[\] = \[([^\]]*)\]/.exec(read('lib/creator/tiers.server.ts'))![1]!;
    expect(list('endpoints/creator.rs', 'PERKS')).toEqual([...perks.matchAll(/'([^']*)'/g)].map((match) => match[1]));
  });

  it('knows the same fields and indexes of research', () => {
    expect(list('endpoints/research.rs', 'FIELDS')).toEqual(
      [...FIELDS].sort((a, b) => a.id - b.id).map((field) => field.name),
    );
    expect(FIELDS.map((field) => field.id).sort()).toEqual(Array.from({ length: FIELDS.length }, (_, n) => n + 11));
    expect(list('endpoints/research.rs', 'SOURCE_IDS')).toEqual([...SOURCE_IDS]);
  });

  it('keeps the study and tool limits of the site', () => {
    const study = rust('endpoints/study.rs');
    expect(list('endpoints/study.rs', 'KINDS')).toEqual([...TEST_KINDS]);
    expect(study).toContain(`const MOST_POINTS: i64 = ${MAX_TEST_POINTS};`);
    expect(study).toContain(`const LEECH_RESET: i32 = ${LEECH_RESET};`);
    expect(study).toContain(`const MOST_FOLDERS: usize = ${MAX_FOLDERS_PER_MEMBER};`);
    const calc = rust('endpoints/calc.rs');
    expect(calc).toContain(`const MOST_NOTEBOOKS: i64 = ${MAX_NOTEBOOKS};`);
    expect(calc).toContain(`const MOST_GRAPHS: i64 = ${CALC_GRAPH_LIMIT};`);
    expect(rust('endpoints/planner.rs')).toContain(`const MOST_PLANS: i64 = ${MAX_PLANS};`);
    expect(rust('endpoints/recipes.rs')).toContain(`const MOST: i64 = ${MAX_RECIPES};`);
  });

  it('knows the same games, segments and choices', async () => {
    const { HEAT_MAX } = await import('@features/altair/engine/data/heat');
    const { REJECT_REASON_KEYS } = await import('@features/altair/engine/runs');
    const { WHEEL_SEGMENTS } = await import('@/lib/wheel/wheel');
    const { SPEEDRUN_VERIFIERS } = await import('@/lib/speedrun/verifier');
    const { WAGER_ELIGIBLE_GAMES } = await import('@/lib/wager/eligible-games');
    const { RANKED_GAMES } = await import('@/lib/ranked/elo');
    const { CHECK_IN_MINUTES } = await import('@/lib/tournaments/checkin');
    const { DEADLINE_HOURS } = await import('@/lib/tournaments/scheduling');
    const { MAX_TOURNAMENT_PLAYERS } = await import('@/lib/wager/constants');
    const altair = rust('endpoints/altair.rs');
    expect(altair).toContain(`const HEAT_MAX: i32 = ${HEAT_MAX};`);
    expect(list('endpoints/altair.rs', 'REASONS')).toEqual([...REJECT_REASON_KEYS]);
    expect(rust('endpoints/wheel.rs')).toContain(
      `[${WHEEL_SEGMENTS.map((s) => `(${s.reward}, ${s.weight})`).join(', ')}];`,
    );
    const speedrun = rust('endpoints/speedrun.rs');
    for (const { game, tier } of SPEEDRUN_VERIFIERS) expect(speedrun).toContain(`("${game}", "${tier}"),`);
    expect(speedrun).toContain(`const GAMES: [(&str, &str); ${SPEEDRUN_VERIFIERS.length}]`);
    const tournaments = rust('endpoints/tournaments.rs');
    for (const { id, title, href } of WAGER_ELIGIBLE_GAMES)
      expect(tournaments).toContain(`("${id}", "${title}", "${href}"),`);
    expect(tournaments).toContain(`const GAMES: [(&str, &str, &str); ${WAGER_ELIGIBLE_GAMES.length}]`);
    expect(list('endpoints/tournaments.rs', 'RANKED')).toEqual(RANKED_GAMES.map((game) => game.id));
    expect(tournaments).toContain(`&[${CHECK_IN_MINUTES.join(', ')}]`);
    expect(tournaments).toContain(`&[${DEADLINE_HOURS.join(', ')}]`);
    expect(tournaments).toContain(`const MOST_PLAYERS: usize = ${MAX_TOURNAMENT_PLAYERS};`);
  });

  it('says which Slice It! replays are playable', () => {
    expect(rust('endpoints/slice_it/boards.rs')).toContain(`const VERSION: &str = "${SLICE_IT_VERSION}";`);
  });

  it('sweeps the same smaller pictures and objects', () => {
    const source = rust('endpoints/admin_b_sweep.rs');
    expect(/FEED_VARIANTS: \[u32; \d+\] = \[([^\]]*)\]/.exec(source)![1]!.split(',').map(Number)).toEqual(
      variantKeysFor('rmharks/a').map((key) => Number(key.slice(key.lastIndexOf('-') + 1))),
    );
    expect(source).toContain(`["${FEED_IMAGE_PREFIX}", "${CARD_SOUND_PREFIX}"]`);
    expect(source).toContain(`CLIPS: &str = "${PRONUNCIATION_PREFIX}"`);
  });

  it('knows the same reserved handles, kinds of report and statuses', () => {
    expect(list('endpoints/admin_b_accounts.rs', 'RESERVED_HANDLES')).toEqual([...RESERVED_HANDLES]);
    // The site's list names one kind twice.
    expect(list('endpoints/admin_b_moderation.rs', 'ENTITY_TYPES')).toEqual([...new Set(REPORT_ENTITY_TYPES)]);
    expect(list('endpoints/admin_b_moderation.rs', 'REASONS')).toEqual([...REPORT_REASONS]);
    expect(list('endpoints/admin_b_moderation.rs', 'SECURITY_STATUSES')).toEqual([...SECURITY_REPORT_STATUSES]);
  });

  it('says of mail and release notes what Node says', () => {
    const says = (rustFile: string, name: string, tsFile: string) => {
      for (const line of list(rustFile, name)) expect(read(tsFile), line).toContain(line);
    };
    says('endpoints/admin_b_mail.rs', 'REASONS', 'lib/email/campaign.server.ts');
    says('endpoints/admin_b_mail.rs', 'REWRITES', 'lib/email/ai.server.ts');
    says('endpoints/admin_b_desk.rs', 'RELEASE', 'lib/developer/ai.server.ts');
  });

  it('asks the database for no table or cache key by a name that is not there', () => {
    const tables = new Set(
      readdirSync(join(ROOT, 'lib/db/schema'))
        .filter((file) => file.endsWith('.ts'))
        .flatMap((file) =>
          [...read(`lib/db/schema/${file}`).matchAll(/pgTable\(\s*'([^']+)'/g)].map((match) => match[1]!),
        ),
    );
    for (const { file, code } of sources.filter(({ file }) => ASKS.test(file)))
      // A name with a bracket right behind it is a function, such as `unnest(`, and no table.
      for (const [, table] of code.matchAll(/\b(?:from|join|(?<!do |for )update|insert into) "?([A-Za-z_]\w*)"?(?=\s)/g))
        // Neither is a keyword: a list of words that a search leaves out reads "from as", an error says "from at most" or "from creator activity", and a statement put together
        // from two texts reads "update set", and `is distinct from true` is a comparison. `embedding` is a table that pgvector's migration makes, outside the schema.
        if (!tables.has(table!) && !['a', 'as', 'at', 'could', 'creator', 'embedding', 'set', 'the', 'this', 'true'].includes(table!))
          expect(code, `${file}: ${table} is no table`).toMatch(new RegExp(`\\b${table} as \\(|lateral|"${table}" as`));
  });
});
