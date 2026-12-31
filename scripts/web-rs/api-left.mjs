/**
 * Which endpoints are still Node's alone, in batches of like size for machines that work at once (docs/rust-api.md).
 *
 *   node scripts/web-rs/api-left.mjs            # a line for each batch
 *   node scripts/web-rs/api-left.mjs <batch>    # its endpoints: what is left of each, its size, and what it needs
 */
import { globSync, readFileSync } from 'node:fs';

/** By what stands behind `/api/`. A name that is in none is `economy`'s. */
const BATCHES = {
  admin:
    'admin internal moderation feedback safety flags experiments analytics rum client-error csp-report ready health pulse security notices promo image-proxy auth email account badge embed oembed unfurl links gif og',
  developer:
    'v1 developer rmhcode connections handles handle rmexchange ai assistant memory translate saved-replies services rideshare wiki datacenter globeset velum2099 presence',
  communities:
    'communities community-pages community-goals group-invites profile profile-links follows circle lists webrings events jams spaces feeds birthday kudos awards reviews advent guides office-hours when friendly creators creator canvas onboarding context-notes stamps photo-of-the-day requests',
  feed: 'rmharks feed comments scheduled notifications push search discovery explore users tags tips home sitewide-announcement qotd moments history trash bulk user-builds builds personas vibe versecraft rmhcharacters studio emoji-packs themes settings preferences series recap wrapped today activity news blog reminders calendar calendar-feed progress referrals viewer museum delight release-notes',
  messages:
    'messages group-chats groupcalls chats chat-folders calls discord rmhtube rmhmusic playlists spotify rmhbox game-night replays saves game-saves albums',
  study:
    'medschools study study-plans study-buddy rmhstudy research library reading toolbox calc-notebooks rmhcalculator recipes schedule doctrine deadlock',
  arcade:
    'slice-it games arcade rmhtype tournaments speedrun leaderboards ranked daily-puzzles altair temple-of-joy signal-forge dream-rift neon-driftway lights-out cursed-logic laundry-sort gabriels-horn void-breaker vega nightrail casino balatro hunt battlepass marathon-lists achievements quests streak wheel',
  economy: '',
};

/** What the crate does not have yet, found by what a handler calls. */
const NEEDS = {
  'a request to another site': /safeFetch|\bfetch\(|AI_PROVIDER|generateText|\/ai\/provider/,
  'files or pictures': /formData\(|\/storage|\bsharp\b|getObject|putObject/,
  mail: /sendEmail/,
  'a stream': /text\/event-stream|createBus|ReadableStream/,
  'another way to sign in': /alternateAuth|withDeveloperApi/,
};

// Use the same literal and named paths as the comparison suite. Unproven handlers still go to Node.
const endpoints = 'web-rs/crates/api/src/endpoints';
const unproven = /const UNPROVEN[^=]*= &\[([^\]]*)\]/.exec(readFileSync(`${endpoints}/mod.rs`, 'utf8'))[1];
const pending = new Set([...unproven.matchAll(/"([^"]+)"/g)].map(([, name]) => name));
const rust = new Set(
  globSync(`${endpoints}/**/*.rs`).flatMap((file) => {
    const source = readFileSync(file, 'utf8');
    const named = new Map(
      [...source.matchAll(/\b(?:let|const) (\w+)(?:: &str)? = "(\/api\/[^"]+)";/g)].map(([, id, path]) => [id, path]),
    );
    return [...source.matchAll(/\bendpoint(?:::<[^(]*>)?\(\s*Method::(\w+),\s*(?:"([^"]+)"|(\w+))/g)]
      .map(([, method, path, id]) => `${method} ${path ?? named.get(id) ?? id}`)
      .filter((name) => !pending.has(name));
  }),
);

const batchOf = new Map(
  Object.entries(BATCHES).flatMap(([batch, names]) =>
    names.split(' ').map((name) => /** @type {const} */ ([name, batch])),
  ),
);

const left = [...globSync('{lib,features}/**/*.server.ts'), ...globSync('app/routes/api/**/*.ts')].flatMap((file) => {
  const source = readFileSync(file, 'utf8');
  const isRoute = file.startsWith('app/');
  const path = isRoute
    ? file
        .replace(/^app\/routes|\.ts$/g, '')
        .split('[.]')
        .map((part) => part.replaceAll('.', '/'))
        .join('.')
        .replace(/\/index$/, '')
    : /^export const route\s*=\s*apiRoute\(\s*'([^']+)'/m.exec(source)?.[1];
  if (!path || path === '/api/$') return [];
  const methods = [
    ...new Set([...source.matchAll(/^\s{2,8}(GET|POST|PUT|PATCH|DELETE)\s*:/gm)].map((match) => match[1])),
  ];
  const open = (methods.length ? methods : ['GET']).filter((method) => !rust.has(`${method} ${path}`));
  if (!open.length) return [];
  const needs = Object.entries(NEEDS).flatMap(([name, found]) => (found.test(source) ? [name] : []));
  if (isRoute && !/defineHandler|implement\(/.test(source)) needs.push('no wrapper in Node: read its own checks');
  const batch = batchOf.get(path.split('/')[2]) ?? 'economy';
  return [{ batch, path, file, open, lines: source.split('\n').length, needs }];
});

const asked = process.argv[2];
if (asked) {
  for (const one of left.filter(({ batch }) => batch === asked).sort((a, b) => (a.path < b.path ? -1 : 1)))
    console.log(
      `${one.open.join(',').padEnd(16)} ${one.path}  ${one.file}:${one.lines}${one.needs.length ? `  [${one.needs.join('; ')}]` : ''}`,
    );
} else {
  const sum = (of) => of.reduce((n, one) => n + one.open.length, 0);
  console.log(`Rust answers ${rust.size}, Node alone ${sum(left)} in ${left.length} files. Awaiting comparison: ${pending.size}.`);
  for (const batch of Object.keys(BATCHES)) {
    const own = left.filter((one) => one.batch === batch);
    console.log(
      `${batch.padEnd(12)} ${String(sum(own)).padStart(4)}  of which wait for more than the database: ${sum(own.filter((one) => one.needs.length))}`,
    );
  }
}
