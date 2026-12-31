/** `npx tsx web-rs/crates/rmhbox-server/traces/wiki_race.ts` */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseWikiHtml, sanitizeWikiHtml, wikiLinkTarget } from '../../../../lib/rmhbox/wiki-race/sanitize';
import { WikiRaceMinigame } from '../../../../server/rmhbox/minigames/wiki-race/handler';
import { note, record, type Game, type Plan } from './drive';

// ─── The sanitizer, on hostile pages ─────────────────────────────

let state = 12345;
const roll = (n: number) => (state = (state * 48271) % 2147483647) % n;
const of = <T>(list: T[]) => list[roll(list.length)];

const tags = [
  'a',
  'A',
  'img',
  'p',
  'P',
  'div',
  'span',
  'b',
  'i',
  'li',
  'ul',
  'ol',
  'table',
  'tr',
  'td',
  'th',
  'tbody',
  'thead',
  'h2',
  'dt',
  'dd',
  'dl',
  'script',
  'style',
  'textarea',
  'option',
  'select',
  'noscript',
  'nav',
  'footer',
  'iframe',
  'svg',
  'math',
  'object',
  'br',
  'hr',
  'wbr',
  'col',
  'center',
  'plaintext',
  'title',
  'template',
  'form',
  'input',
  'meta',
  'link',
  'base',
  'sup',
  'ruby',
  'rt',
  'figure',
  'x-y',
  'a:b',
  'ſ',
];
const attrNames = [
  'href',
  'HREF',
  'src',
  'SRC',
  'class',
  'Class',
  'alt',
  'width',
  'height',
  'colspan',
  'rowspan',
  'data-wiki-target',
  'onerror',
  'onclick',
  'style',
  'id',
  'srcset',
  '__proto__',
  '=x',
  'href',
  'class',
];
const attrValues = [
  './Paris',
  './Caf%C3%A9',
  './Bad%E0%A4%A',
  './A#b',
  './File:X',
  'javascript:alert(1)',
  'http://x.test/a.png',
  '//x.test/a.png',
  'HTTPS://x.test/a',
  'data:image/svg+xml,<svg onload=alert(1)>',
  'mw-editsection',
  'mw-ref reference',
  'stripped-link',
  '"><script>alert(1)</script>',
  "'><img src=x onerror=alert(1)>",
  '&quot;&gt;&lt;',
  '&amp',
  '&ampx',
  '&amp=1',
  '&#x3c;script&#62;',
  '&#128;',
  '&#0;',
  '&#xD800;',
  '&#99999999;',
  '&notin;',
  '&notit;',
  '&copy',
  '&nbsp;',
  './%22onmouseover=%22x',
  '10',
  '',
  'a b',
  './',
  'é 日本',
  './a&amp;b',
  '&lt;/a>',
  'x>y',
];
const texts = [
  'hi',
  ' ',
  '\n',
  'a < b',
  '1 > 0',
  '&',
  '&amp;',
  '&lt;script&gt;',
  '&nbsp',
  '&#x27;',
  '"quoted"',
  "'",
  '<',
  '>',
  '</',
  '<!-- c -->',
  '<!---->',
  '<!-->',
  '<!-- unterminated',
  '<!DOCTYPE html>',
  '<?xml ?>',
  '<![CDATA[<b>x</b>]]>',
  '<![CDATA[',
  'é日本🎉',
  '= "',
];

function piece(depth: number): string {
  const kind = roll(10);
  if (kind < 3 || depth > 4) return of(texts);
  const tag = of(tags);
  let attrs = '';
  for (let i = roll(4); i > 0; i--) {
    const name = of(attrNames);
    const value = of(attrValues);
    const quote = of(['"', "'", '']);
    attrs +=
      of([' ', ' ', '\n', '  ']) + (roll(8) === 0 ? name : `${name}${of(['=', '=', ' = '])}${quote}${value}${quote}`);
  }
  const end = of(['>', '>', '>', '/>', ' >', '']);
  let inner = '';
  for (let i = roll(4); i > 0; i--) inner += piece(depth + 1);
  const close = roll(6) === 0 ? '' : roll(10) === 0 ? `</${of(tags)}>` : `</${tag}>`;
  return `<${tag}${attrs}${end}${inner}${close}`;
}

const fixed = [
  '<a href="./Paris" title="x" onclick="evil()">Paris</a>',
  '<a href="javascript:alert(1)">go</a>',
  '<p onmouseover="x()">hi<script>alert(1)</script><style>p{}</style></p>',
  '<iframe src="//evil"></iframe><object data="x">t</object>',
  '<noscript><img src=x onerror=alert(1)></noscript>ok',
  '<span class="mw-editsection">[edit]</span>x<sup class="reference">[1]</sup>',
  '<img src="//upload.wikimedia.org/a.png" alt="a" width="10" onerror="x()">',
  '<img src="data:image/svg+xml,<svg onload=alert(1)>">',
  '<p>a &lt;script&gt; &amp; b</p><p>next<div>in</div></p></p>',
  '<ul><li>a<li>b</ul><table><tr><td>1<td>2<tr><td>3</table>',
  '<!DOCTYPE html><html><head><title>T</title><meta charset="utf-8"></head><body id="mwAA"><section data-mw-section-id="0"><p><b>Paris</b> is the <a rel="mw:WikiLink" href="./Capital_city" title="Capital city">capital</a> of <a href="./France">France</a>.<sup about="#mwt1" class="mw-ref reference"><a href="./Paris#cite_note-1"><span class="mw-reflink-text">[1]</span></a></sup></p></section></body></html>',
  '<b><div>x</b>y</div>',
  '<p><p><p>',
  '<a <b> c="1>2" href=./X>y</a>',
  '<a href=./X/>y</a><br/><img src=https://x/a/>',
];
const hostile = [...fixed];
for (let i = 0; i < 1500; i++) {
  let html = '';
  for (let j = 1 + roll(5); j > 0; j--) html += piece(0);
  hostile.push(html);
}
const lines = hostile.map((html) => {
  const root = parseWikiHtml(html);
  const links = new Set<string>();
  for (const a of root.querySelectorAll('a[href]')) {
    const title = wikiLinkTarget(a.getAttribute('href') || '');
    if (title !== null) links.add(title);
  }
  return JSON.stringify({ html, clean: sanitizeWikiHtml(root), links: [...links].sort() });
});
writeFileSync(join(import.meta.dirname, '../tests/traces/wiki_race_sanitize.jsonl'), lines.join('\n') + '\n');
console.log(`sanitizer: ${lines.length} pages`);

// ─── Games ───────────────────────────────────────────────────────

const asked: { url: string; resolve: (r: unknown) => void }[] = [];
globalThis.fetch = ((url: string) => {
  note({ request: 'Fetch' });
  return new Promise((resolve) => asked.push({ url, resolve }));
}) as typeof fetch;

const places = ['Aa', 'Bb_(c)', "Café_d'or", 'Ee', 'Ff,_g', 'Gg', 'Hh', 'Ii', 'Stem_cells', 'Jj', 'Kk', 'Ll'];

async function answer(g: Game) {
  const next = asked.shift();
  if (!next) return;
  const title = decodeURIComponent(next.url.split('/page/html/')[1]);
  const goal = g.handler.state.articlePair.targetArticle.title as string;
  let status = 200;
  if (g.chance(0.08)) status = 404;
  let url = next.url;
  if (g.chance(0.12))
    url = `${next.url.split('/page/html/')[0]}/page/html/${encodeURIComponent(g.chance(0.3) ? goal : `${title}_x`)}`;
  const links = [g.pick(places), g.pick(places), g.pick(places)];
  if (g.chance(0.35)) links.push(goal);
  const text = `<p>${title.replace(/[<&]/g, '')}</p>${links.map((l) => `<a href="./${encodeURIComponent(l)}">${l}</a>`).join(' ')}<script>x</script>`;
  const response = { ok: status === 200, status, url, headers: { get: () => null }, text: async () => text };
  await g.answer({ status, url, text }, () => next.resolve(response), g.pick([10, 10, 400, 2000]));
}

async function play(g: Game) {
  let joined = false;
  for (let turn = 0; turn < 140 && !g.finished(); turn++) {
    const h = g.handler;
    const players = [...h.context.players.keys()] as string[];
    const user = g.pick(players);
    const ps = h.state.playerStates.get(user);
    const act = g.pick([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    if (asked.length && (g.chance(0.55) || act === 0)) await answer(g);
    else if (h.state.phase !== 'NAVIGATION') {
      if (g.chance(0.2)) await g.state(g.chance(0.5) ? user : null);
      if (g.chance(0.1)) await g.input(user, 'NAVIGATE', { targetTitle: 'Aa' }, 100);
      await g.wait(g.pick([1100, 3000, 5200, 8100]));
    } else if (act < 6) {
      const links = [...(ps?.currentArticleLinks ?? [])] as string[];
      const goal = h.state.articlePair.targetArticle.title as string;
      const target = links.includes(goal) && g.chance(0.6) ? goal : links.length ? g.pick(links) : 'Nowhere';
      await g.input(
        user,
        'NAVIGATE',
        { targetTitle: g.chance(0.1) ? ` ${target} ` : target },
        g.pick([20, 100, 700, 2500]),
      );
    } else if (act === 6 && ps) {
      const index = g.pick([0, 0, 1, ps.path.length - 1, ps.path.length, -1, 0.5]);
      const title = g.chance(0.85) ? (ps.path[index] ?? 'x') : 'wrong';
      await g.input(user, 'GO_BACK', { targetTitle: title, pathIndex: index }, g.pick([50, 1500]));
    } else if (act === 7) {
      await g.input(
        user,
        g.pick(['NAVIGATE', 'GO_BACK']),
        g.pick([{}, null, { targetTitle: '' }, { targetTitle: 'x'.repeat(301) }, []]),
      );
      if (g.chance(0.3)) await g.input('zed', 'NAVIGATE', { targetTitle: 'Aa' });
    } else if (act === 8 && g.chance(0.4)) {
      await g.op('pause');
      await g.wait(4000);
      await g.state(user);
      await g.op('resume');
    } else if (act === 9 && g.chance(0.5)) {
      await g.member('disconnect', user);
      if (g.chance(0.5)) await g.wait(1000);
      await g.member('reconnect', user);
    } else if (act === 10) {
      await g.state(g.chance(0.6) ? user : null);
      if (!joined && g.chance(0.2)) {
        joined = true;
        await g.member('join', 'late');
      }
    } else await g.wait(g.pick([500, 5000, 20000]));
  }
  await g.state('ann');
  await g.state(null);
  await g.results();
  asked.length = 0;
}

const names = ['ann', 'bo', 'cy', 'di'];
const plan = (seed: number, players: number, settings: Record<string, boolean | number | string>): Plan => ({
  game: 'wiki-race',
  Handler: WikiRaceMinigame,
  players: names.slice(0, players),
  settings,
  seed,
  play,
});

await record('wiki_race', [
  plan(1, 3, {}),
  plan(2, 2, { totalRounds: 2, navDuration: 60 }),
  plan(3, 4, { totalRounds: 4, navDuration: 90, enableEfficiencyBonus: false }),
  plan(4, 2, { totalRounds: 3, enableOneAwayPoints: false }),
  plan(5, 1, { totalRounds: 2 }),
  plan(6, 3, { totalRounds: 3, navDuration: 40 }),
  plan(7, 3, {}),
  plan(8, 4, { totalRounds: 2 }),
]);
