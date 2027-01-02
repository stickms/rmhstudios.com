#!/usr/bin/env node
/**
 * Writes docs/react-left.md: every address of the React router that Rust does not wholly answer.
 *
 *   pnpm gen && node scripts/web-rs/react-left.mjs
 *
 * Read from the router's generated tree and from what `rmh-web` itself answers from: the pages of `crates/pages`
 * and `crates/med`, each game's `page.json`, and its own documents (`affairs.rs`, `standalone.rs`). What a script cannot
 * see, a page that is Rust's and leaves some requests to React, is in PARTLY below: change it with the page.
 */
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { rustPages } from './rust-page-paths.mjs';

/** An address with the names of its parts taken out, as the router and Rust's list both have it. */
const plain = (path) =>
  path
    .replace(/[$:][A-Za-z]*/g, '$')
    .replace(/\*[a-z]+$/, '$')
    .replace(/(.)\/$/, '$1');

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

// ── What Rust has ──
const GAMES = 'web-rs/games';
/** A game's addresses: those its page.json lists, or the one of its app or feature. One that `waits` is React's. */
const gameAt = (id) => {
  const file = `${GAMES}/${id}/page.json`;
  if (!existsSync(file)) return [];
  const own = JSON.parse(readFileSync(file, 'utf8'));
  if (own.pages) return own.pages.filter((page) => !page.waits && !page.react).map((page) => page.path);
  if (own.app) return [own.app.path];
  const feature = readFileSync(`features/${id}/feature.ts`, 'utf8');
  const base = /basePath: '([^']+)'/.exec(feature)?.[1];
  if (!base) throw new Error(`features/${id}/feature.ts names no basePath`);
  return [base];
};
const here = new Set(rustPages().map(plain));
const games = new Set(readdirSync(GAMES).flatMap(gameAt).map(plain));
/** `affairs.rs` and `standalone.rs`. */
const own = new Set(['/rmh-internal-affairs', '/rmh-internal-affairs/$', '/offline']);
/** Each chosen address of a `$` route is a page of its own in Rust: `/deeplink/atlas/motor` and the others. */
const each = (path) => path.endsWith('/$') && [...here].some((rust) => rust.startsWith(path.slice(0, -1)));
const drawn = (path) => [here, games, own].some((set) => set.has(plain(path))) || each(plain(path));

/** The server's own answers that are not pages. */
const isFile = (path) =>
  /\.(xml|txt|json)$|apple-app-site|^\/handle$|^\/vibe-frame$|^\/sitemaps\/|^\/oauth\/(ask|sign-in)$/.test(path);
/** Rust's pages and games that still hand some requests to React: address, what. */
const PARTLY = [
  [
    '/elections/*, /library, /library/:slug, /study/:deckId/edit, …',
    'Cases written in docs/web-rs.md, “What React still draws”',
  ],
  ['every page', '`WEB_RS_MEMBERS=0` and `WEB_RS=0`, the switches back. They go with React, area by area'],
  ['a page that `asks`', 'An answer that is not what the page expects (`Answers::said` gives None)'],
  ['a game', 'A member Node does not name in time (`Site::game`)'],
  ['a game for members (`members` in its page.json)', 'A visitor, whom the React route sends to sign in'],
  ['/v, /v/new, /v/:slug', '`?react=1` (`reactQuery` in its page.json)'],
  [
    'an address with nothing',
    'Node still answers it, and Rust replaces its 404 page: when React goes, Rust must tell an unknown address itself',
  ],
  ['/admin/*', 'Anyone not an admin is sent away by React'],
  ['/spaces/:id', 'A site admin (moderating a room)'],
  ['/compete', 'A member who shut themselves out of money games, at `?tab=wagers`'],
  ['/wager/:id', 'The same member'],
  ['/rmexchange/trade/:id', 'A card the reader may not read (React says not found)'],
  ['/news/:slug', 'A story written for the site, in a build without its island widgets'],
  ['/personas/:id', 'A site admin who does not own the persona (moderation button)'],
  ['/c/:slug, /thread/:rootId, /u/:userid/post/:postid', 'What is no post at all (`Post::can_draw`)'],
];

/** The router's addresses that only send a reader on, which `redirect` and `moved.rs` of `crates/pages/registry` do. */
const MOVED =
  /^\/(search|reading|psychology|profile\/\$id|sohumbum2\/\$date|games\/groups\/\$slug|user-builds\/(submit|\$slug)|services\/(fashion|rebar-rutabaga)|rmh-pmc\/(operators|intelligence|newsroom)|rmh-capital\/(governance|strategy)|rmh-research\/(credits|archive)|deeplink\/\$page)$/;
const left = routes.filter((path) => !drawn(path) && !MOVED.test(path));
const groups = new Map();
for (const path of left) {
  const root = `/${path.split('/')[1] ?? ''}`;
  groups.set(root, [...(groups.get(root) ?? []), path]);
}
const rows = (file) =>
  [...groups]
    .map(([root, paths]) => [root, paths.filter((path) => isFile(path) === file)])
    .filter(([, paths]) => paths.length)
    .map(([root, paths]) => `| \`${root}\` | ${paths.map((path) => `\`${path}\``).join(' ')} |`);
const table = (head, lines) => [head, head.replace(/[^|]+/g, ' --- '), ...lines].join('\n');
const md = `# What React still answers

Written by \`node scripts/web-rs/react-left.mjs\` (after \`pnpm gen\`). Do not edit the tables; change the script, whose
\`PARTLY\` list holds what a script cannot see. React goes when all are empty.

${routes.length} addresses in the router, ${routes.length - left.length} of them answered by Rust, ${left.length} not.

## Rust's, but not for every request

${table(
  '| Address | Left to React |',
  PARTLY.map(([at, what]) => `| ${at} | ${what} |`),
)}

## Pages not in Rust

${table('| Under | Addresses |', rows(false))}

## Files Node still writes

${table('| Under | Addresses |', rows(true))}
`;
writeFileSync('docs/react-left.md', md);
console.log(`${left.length} of ${routes.length} left; pages: ${left.filter((path) => !isFile(path)).join(' ')}`);
