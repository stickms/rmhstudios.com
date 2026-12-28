/**
 * Static documents (lib/static-document.ts): a route that opts in with
 * `staticData: { staticDocument: true }` must reach the browser, on a first
 * load, with no client JavaScript at all — no entry module, no modulepreload —
 * while still carrying its text and the inline pre-paint script that sets the
 * edition. Read off the built server, so it checks what a visitor gets.
 *
 * The routes are found by their flag, so a new opt-in is covered without
 * touching this file; an ordinary page is checked too, so the test cannot pass
 * by matching nothing.
 */
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { BASE_URL } from './lib/client';

const ROUTES = join(import.meta.dirname, '..', '..', 'app', 'routes');

function staticRoutes(dir = ROUTES): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const file = join(dir, name);
    if (statSync(file).isDirectory()) out.push(...staticRoutes(file));
    else if (/\.tsx$/.test(name)) {
      const src = readFileSync(file, 'utf8');
      if (!/staticDocument:\s*true/.test(src)) continue;
      const path = /createFileRoute\(\s*'([^']+)'/.exec(src)?.[1];
      if (path && !path.includes('$')) out.push(path.replace(/^\/_site/, '').replace(/(.)\/$/, '$1') || '/');
    }
  }
  return out.sort();
}

async function html(path: string): Promise<string> {
  const res = await fetch(BASE_URL + path, { redirect: 'manual' });
  expect(res.status, path).toBe(200);
  return res.text();
}

const moduleScripts = (h: string) => h.match(/<script[^>]*type="module"[^>]*>/g) ?? [];
const modulePreloads = (h: string) => h.match(/<link[^>]*rel="modulepreload"[^>]*>/g) ?? [];

describe('static documents', () => {
  const routes = staticRoutes();

  it('finds the opted-in routes', () => {
    expect(routes).toEqual(expect.arrayContaining(['/cookies', '/copyright', '/privacy', '/terms', '/quotes']));
  });

  it.each(routes)('%s ships no client JavaScript, and still its text and pre-paint', async (path) => {
    const h = await html(path);
    expect(moduleScripts(h)).toEqual([]);
    expect(modulePreloads(h)).toEqual([]);
    // Links are real document loads, so the page warms the next one (lib/static-document.ts).
    expect(h).toContain('type="speculationrules"');
    expect(h).toContain('@view-transition');
    // And the shell offers nothing that cannot work without the app: no cookie banner (nothing loads that needs consent),
    // no back-to-top button, and the globe is a real link to the sections page.
    expect(h).not.toContain('data-floating="cookie"');
    expect(h).not.toContain('fab-lane');
    expect(h).toMatch(/<a (?=[^>]*class="globe-nav__fallback")[^>]*href="\/sections"/);
    expect(h).not.toMatch(/<noscript><a [^>]*class="globe-nav__fallback"/);
    expect(h).toContain('id="rmh-prepaint"');
    expect(h.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').length).toBeGreaterThan(2000);
  });

  it('an ordinary page of the app still boots it', async () => {
    // One Rust does not draw yet (web-rs/crates/ui/src/pages/mod.rs).
    const h = await html('/explore');
    expect(moduleScripts(h).length).toBeGreaterThan(0);
    // The app's links are client-side navigations: no speculation rules (see __root.tsx).
    expect(h).not.toContain('type="speculationrules"');
    expect(modulePreloads(h).length).toBeGreaterThan(0);
  });

  it('an ordinary page under the site shell keeps its normal shell: the cookie banner, and the globe link in <noscript>', async () => {
    const h = await html('/news');
    expect(h).toContain('data-floating="cookie"');
    const link = /<noscript><a ([^>]*)>/.exec(h)?.[1];
    expect(link).toContain('class="globe-nav__fallback"');
    expect(link).toContain('href="/sections"');
    expect(h).toContain('fab-lane');
  });
});
