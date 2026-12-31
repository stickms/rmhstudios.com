// What the route handlers of TypeScript answer for each address of a list. See run.sh.
import { readFileSync, writeFileSync } from 'node:fs';
import { Route as apple } from '@/app/routes/[.]well-known.apple-app-site-association';
import { Route as android } from '@/app/routes/[.]well-known.assetlinks[.]json';
import { Route as blog } from '@/app/routes/blog.rss[.]xml';
import { Route as build } from '@/app/routes/builds.$slug.rss[.]xml';
import { Route as community } from '@/app/routes/c.$slug.rss[.]xml';
import { Route as updates } from '@/app/routes/games_.$gameId.updates.rss[.]xml';
import { Route as news } from '@/app/routes/news.rss[.]xml';
import { Route as story } from '@/app/routes/news.stories.$slug.rss[.]xml';
import { Route as tag } from '@/app/routes/tag.$tag.rss[.]xml';
import { Route as user } from '@/app/routes/u.$handle.rss[.]xml';
import { Route as index } from '@/app/routes/sitemap[.]xml';
import { Route as child } from '@/app/routes/sitemaps.$name';

const routes: [RegExp, unknown, string?][] = [
  [/^\/\.well-known\/apple/, apple],
  [/^\/\.well-known\/asset/, android],
  [/^\/blog\/rss\.xml$/, blog],
  [/^\/news\/rss\.xml$/, news],
  [/^\/news\/stories\/([^/]+)\/rss\.xml$/, story, 'slug'],
  [/^\/tag\/([^/]+)\/rss\.xml$/, tag, 'tag'],
  [/^\/u\/([^/]+)\/rss\.xml$/, user, 'handle'],
  [/^\/c\/([^/]+)\/rss\.xml$/, community, 'slug'],
  [/^\/builds\/([^/]+)\/rss\.xml$/, build, 'slug'],
  [/^\/games\/([^/]+)\/updates\/rss\.xml$/, updates, 'gameId'],
  [/^\/sitemap\.xml$/, index],
  [/^\/sitemaps\/([^/]+)$/, child, 'name'],
];

void (async () => {
  const [list, out] = process.argv.slice(2);
  for (const address of readFileSync(list!, 'utf8').split('\n').filter(Boolean)) {
    const found = routes.find(([pattern]) => pattern.test(address))!;
    const params = found[2] ? { [found[2]]: found[0].exec(address)![1] } : {};
    const handler = (found[1] as { options: { server: { handlers: { GET: (a: unknown) => Promise<Response> } } } }).options.server.handlers.GET;
    const response = await handler({ params, request: new Request(`http://x${address}`) });
    console.log(address, response.status, response.headers.get('content-type'), '|', response.headers.get('cache-control'), '|', response.headers.get('vary') ?? '');
    if (response.status === 200) writeFileSync(`${out}/${address.slice(1).replaceAll('/', '_')}`, Buffer.from(await response.arrayBuffer()));
  }
  process.exit(0);
})();
