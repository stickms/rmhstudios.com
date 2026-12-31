#!/usr/bin/env node
/**
 * Writes docs/react-left.md: every address of the React router that Rust does not wholly answer, and who is writing it.
 *
 *   pnpm gen && node scripts/web-rs/react-left.mjs
 *
 * Read from the router's generated tree, the Rust list of pages, `web-rs/games/`, `web-rs/sites/` and, for what is being
 * written, the same three on every `origin/claude/port-*` branch as last fetched. What a script cannot see, a page that
 * is Rust's and leaves some requests to React, is in PARTLY below: change it with the page.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';

const git = (...args) => {
  try {
    return execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
  } catch {
    return '';
  }
};
const MODS = 'web-rs/crates/ui/src/pages/mod.rs';
const pagesOf = (source) =>
  [...source.split('pub static PARTS')[0].matchAll(/^ {8}path: "([^"]+)"/gm)].map((m) => m[1]);
/** An address with the names of its parts taken out, as the router and Rust's list both have it. */
const plain = (path) => path.replace(/[$:][A-Za-z]*/g, '$').replace(/(.)\/$/, '$1');

// ── What the router has ──
const tree = readFileSync('app/routeTree.gen.ts', 'utf8');
const block = tree.slice(tree.indexOf('export interface FileRoutesByFullPath {'));
const routes = [
  ...new Set(
    [...block.slice(0, block.indexOf('\n}')).matchAll(/^ {2}'([^']+)':/gm)]
      .map((m) => m[1].replace(/(.)\/$/, '$1'))
      .filter((path) => path !== '/api' && !path.startsWith('/api/')),
  ),
].sort();

// ── What Rust has, here ──
const folders = (ref, dir) =>
  (ref
    ? git('ls-tree', '-d', '--name-only', ref, `${dir}/`).split('\n').filter(Boolean)
    : (() => {
        try {
          return readdirSync(dir, { withFileTypes: true })
            .filter((e) => e.isDirectory())
            .map((e) => `${dir}/${e.name}`);
        } catch {
          return [];
        }
      })()
  ).map((path) => path.split('/').pop());

/** A game's folder and the addresses it answers, where that is not `/<folder>` alone. */
const GAME_AT = (id) => {
  if (id === 'kit' || id === 'gl') return [];
  if (id === 'daily-hub') return ['/daily'];
  if (id.startsWith('daily-')) return [`/daily/${id.slice(6)}`];
  if (id === 'tf2-hub') return ['/tf2'];
  if (id === 'tf2-hud-editor') return ['/tf2/hud-editor'];
  if (id === 'tf2-loadouts') return ['/tf2/loadout'];
  return [`/${id}`];
};
const SITE_AT = { cars: '/rmh-cars', fashion: '/rmh-fashion', rebar: '/rebar-rutabaga' };
const under = (root, path) => path === root || path.startsWith(`${root}/`);

const here = new Set(pagesOf(readFileSync(MODS, 'utf8')).map(plain));
const gamesHere = folders(null, 'web-rs/games').flatMap(GAME_AT);
const sitesHere = folders(null, 'web-rs/sites')
  .map((id) => SITE_AT[id])
  .filter(Boolean);
const drawn = (path) => here.has(plain(path)) || gamesHere.includes(path) || sitesHere.some((s) => under(s, path));

// ── What is being written ──
const branches = git('for-each-ref', '--format=%(refname:short)', 'refs/remotes/origin/claude/port-*')
  .split('\n')
  .filter((ref) => ref && !ref.endsWith('/port-wave'));
const writing = branches.map((ref) => ({
  name: ref.replace('origin/claude/', ''),
  pages: new Set(pagesOf(git('show', `${ref}:${MODS}`)).map(plain)),
  games: folders(ref, 'web-rs/games').flatMap(GAME_AT),
  sites: folders(ref, 'web-rs/sites')
    .map((id) => SITE_AT[id])
    .filter(Boolean),
}));
/** The queue of docs/rust-wave.md: what a claim names before any of it is pushed. */
const CLAIMED = [
  [['/rmh-research', '/elections', '/deadlock', '/adaptive-intelligence'], 'research'],
  [
    ['/dunesday', '/kaikaidebtcounter', '/sohumtracker', '/sohumbum', '/sohumbum2', '/strategies', '/rmhcode'],
    'dunesday',
  ],
  [['/v', '/black-lives-matter', '/design', '/embed', '/replays', '/ref', '/offline'], 'dunesday'],
  [['/library', '/rmhstudy'], 'reader'],
  [['/tf2'], 'tf2-hud, tf2-c'],
  [['/half-life-2', '/portal', '/csgo'], 'hl2'],
  [['/hearthworks'], 'hearthworks'],
  [['/kowloon-knockout', '/velum2099', '/neon-driftway'], 'kowloon'],
];
/** The server's own answers that are not pages: the queue's `shares`. */
const isFile = (path) =>
  /\.(xml|txt|json)$|apple-app-site|^\/handle$|^\/vibe-frame$|^\/oauth\/(ask|sign-in)$/.test(path);
/** A route that only frames or redirects for the ones under it. */
const by = (path) => {
  if (isFile(path)) return 'shares';
  const names = writing
    .filter((b) => b.pages.has(plain(path)) || b.games.includes(path) || b.sites.some((s) => under(s, path)))
    .map((b) => b.name);
  if (names.length) return names.slice(0, 2).join(', ');
  const claim = CLAIMED.find(([roots]) => roots.some((root) => under(root, path)));
  if (claim) return `claimed: ${claim[1]}`;
  // A game's further screens are its writer's.
  const root = `/${path.split('/')[1]}`;
  const owner = writing.find((b) => b.games.includes(root) && !gamesHere.includes(root));
  return owner ? owner.name : 'nobody';
};

/** Rust's pages and games that still hand some requests to React: address, what, who. */
const PARTLY = [
  [
    '/login, /reset-password, /oauth/consent, /account/connect',
    'WebAssembly off or a file lost (the `rmh-react` cookie): these cannot yet sign in with plain JavaScript, so React cannot go',
    'nobody',
  ],
  [
    '/elections/*, /library, /library/:slug, /study/:deckId/edit, …',
    'Cases written in docs/web-rs.md, “What React still draws”',
    'their writers',
  ],
  ['every page', '`WEB_RS_MEMBERS=0` and `WEB_RS=0`, the switches back', 'goes with React'],
  ['a game', 'A member Node does not name in time (`Site::game`)', 'nobody'],
  [
    'an address with nothing',
    'Node still answers it, and Rust replaces its 404 page: when React goes, Rust must tell an unknown address itself',
    'port-admin-b',
  ],
  [
    '/blog/:slug',
    'A signed-in reader, `?p=`, a draft or a 404, a Log with glossary links, marked passages or public notes, an `article-end` ad build',
    'port-admin-b',
  ],
  ['/admin/*', 'Anyone not an admin is sent away by React', 'port-admin-b'],
  ['/spaces/:id', 'A site admin (moderating a room)', 'nobody'],
  ['/compete', 'A member who shut themselves out of money games, at `?tab=wagers`', 'nobody'],
  ['/wager/:id', 'The same member', 'nobody'],
  ['/rmexchange/trade/:id', 'A card the reader may not read (React says not found)', 'nobody'],
  ['/news/:slug', 'A story written for the site, in a build without its island widgets', 'nobody'],
  ['/personas/:id', 'A site admin who does not own the persona (moderation button)', 'nobody'],
  ['/c/:slug, /thread/:rootId, /u/:userid/post/:postid', 'What is no post at all (`Post::can_draw`)', 'nobody'],
];

/** The router's addresses that only send a reader on, which `pages::redirect` and `pages/moved.rs` do. */
const MOVED =
  /^\/(search|reading|psychology|profile\/\$id|sohumbum2\/\$date|games\/groups\/\$slug|user-builds\/(submit|\$slug)|services\/(fashion|rebar-rutabaga)|rmh-pmc\/(operators|intelligence|newsroom)|rmh-capital\/(governance|strategy)|rmh-research\/(credits|archive)|deeplink\/\$page)$/;
const left = routes.filter((path) => !drawn(path) && !MOVED.test(path));
const groups = new Map();
for (const path of left) {
  const writer = by(path);
  const root = `/${path.split('/')[1] ?? ''}`;
  const key = `${writer}\u0000${root}`;
  groups.set(key, [...(groups.get(key) ?? []), path]);
}
const rows = [...groups]
  .map(([key, paths]) => {
    const [writer, root] = key.split('\u0000');
    return { writer, root, paths };
  })
  .sort((a, b) => Number(b.writer === 'nobody') - Number(a.writer === 'nobody') || a.root.localeCompare(b.root));
const table = (head, lines) => [head, head.replace(/[^|]+/g, ' --- '), ...lines].join('\n');
const md = `# What React still answers

Written by \`node scripts/web-rs/react-left.mjs\` (after \`pnpm gen\` and a fetch). Do not edit the tables; change the
script, whose \`PARTLY\` list holds what a script cannot see. React goes when both are empty.

${routes.length} addresses in the router, ${routes.length - left.length} of them drawn by Rust on this branch, ${left.length} not.

## Rust's, but not for every request

${table(
  '| Address | Left to React | Writing it |',
  PARTLY.map(([at, what, who]) => `| ${at} | ${what} | ${who} |`),
)}

## Not in Rust on this branch

${table(
  '| Under | Writing it | Addresses |',
  rows.map((r) => `| \`${r.root}\` | ${r.writer} | ${r.paths.map((p) => `\`${p}\``).join(' ')} |`),
)}
`;
writeFileSync('docs/react-left.md', md);
console.log(
  `${left.length} of ${routes.length} left; nobody: ${rows
    .filter((r) => r.writer === 'nobody')
    .flatMap((r) => r.paths)
    .join(' ')}`,
);
