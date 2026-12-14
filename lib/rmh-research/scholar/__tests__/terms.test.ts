/**
 * The sources' terms, held by grep: no banned service is named in code, no request carries an email, and every
 * outbound request goes through `sourceFetch`, which names the site in the User-Agent.
 */
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { USER_AGENT } from '../openalex.server';

const ROOT = fileURLToPath(new URL('../../../../', import.meta.url));
const DIRS = ['lib/rmh-research', 'components/rmh-research'];
/** Hosts and parameters the site never sends a request to or with. Lower case, as they appear in a URL. */
const BANNED = ['semanticscholar', 'orcid.org/v', 'pub.orcid.org', 'api.orcid.org', 'core.ac.uk', 'adsabs', 'unpaywall', 'scholar.google', 'mailto=', 'email='];
/** The only files that may call `fetch(` themselves: the one door, and PR2's PDF fetcher (which uses `safeFetch`). */
const FETCHERS = new Set(['lib/rmh-research/scholar/net/http.server.ts', 'lib/rmh-research/scholar/pdf.server.ts']);

function sources(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(join(ROOT, dir))) {
    const path = join(dir, name);
    if (name === '__tests__' || name === 'node_modules') continue;
    if (statSync(join(ROOT, path)).isDirectory()) out.push(...sources(path));
    else if (/\.(ts|tsx)$/.test(name)) out.push(path);
  }
  return out;
}

const FILES = DIRS.flatMap(sources);
const read = (file: string) => readFileSync(join(ROOT, file), 'utf8');

describe('source terms', () => {
  it('scans the microsite’s code', () => {
    expect(FILES.length).toBeGreaterThan(40);
  });
  it.each(BANNED)('never names %s', (term) => {
    const hits = FILES.filter((f) => read(f).includes(term)).map((f) => relative(ROOT, join(ROOT, f)));
    expect(hits).toEqual([]);
  });
  it('calls fetch only through the one door', () => {
    // `globalThis.fetch(` and `window.fetch(` count too: only the look-behind on a word character keeps `refetch(` out.
    const hits = FILES.filter((f) => !FETCHERS.has(f) && /(?<![\w$])fetch\(/.test(read(f)));
    expect(hits).toEqual([]);
  });
  it('sends every source request through sourceFetch', () => {
    const clients = FILES.filter((f) => /^lib\/rmh-research\/scholar\/(clients\/[\w-]+|pubmed|openalex)\.server\.ts$/.test(f));
    expect(clients.length).toBeGreaterThanOrEqual(9);
    for (const f of clients) {
      expect(read(f), f).toMatch(/from '(\.\.?\/)+(net\/)?http\.server'|from '\.\/net\/http\.server'/);
      // Importing the door is not enough: each client sends its requests through it.
      expect(read(f), f).toMatch(/\bsource(Fetch|Json)(<[^>]*>)?\(/);
    }
  });
  it('names the site, and nobody, in the User-Agent', () => {
    expect(USER_AGENT).toBe('rmhstudios-research/1.0 (+https://rmhstudios.com/rmh-research)');
    expect(read('lib/rmh-research/scholar/net/http.server.ts')).toContain("'user-agent': USER_AGENT");
  });
});
