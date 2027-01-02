/**
 * Static documents (lib/static-document.ts): a route that opts in with
 * `staticData: { staticDocument: true }` must reach the browser, on a first
 * load, without the app — no entry module, no modulepreload — while still
 * carrying its text and the inline pre-paint script that sets the edition. The
 * one script it has is the planet's (lib/planet/widget.ts): the way around the
 * site is the same on every page, and is links without it. Read off the built
 * server, so it checks what a visitor gets.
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

/** The scripts of the page itself, not what an inline script or a string says of one. */
const moduleScripts = (h: string) =>
  h.replace(/(<script[^>]*>)[\s\S]*?<\/script>/g, '$1').match(/<script[^>]*type="module"[^>]*>/g) ?? [];
const PLANET = /(?:src|href)="\/islands\/assets\/planet-[^"]+\.js"/;
/** The globe's button needs its script; until that runs (globe-nav.css) this real link stands in its place. */
const SECTIONS = /<a (?=[^>]*class="globe-nav__fallback")[^>]*href="\/sections"/;
const modulePreloads = (h: string) => h.match(/<link[^>]*rel="modulepreload"[^>]*>/g) ?? [];

describe('static documents', () => {
  const routes = staticRoutes();

  it('finds the opted-in routes', () => {
    expect(routes).toEqual(expect.arrayContaining(['/cookies', '/copyright', '/privacy', '/terms', '/quotes']));
  });

  it.each(routes)('%s ships no client JavaScript, and still its text and pre-paint', async (path) => {
    const h = await html(path);
    expect(moduleScripts(h).filter((tag) => !PLANET.test(tag))).toEqual([]);
    expect(modulePreloads(h).filter((tag) => !PLANET.test(tag))).toEqual([]);
    // Links are real document loads, so the page warms the next one (lib/static-document.ts).
    expect(h).toContain('type="speculationrules"');
    expect(h).toContain('@view-transition');
    // And the shell offers nothing that cannot work without the app: no cookie banner (nothing loads that needs consent),
    // no back-to-top button.
    expect(h).not.toContain('data-floating="cookie"');
    expect(h).not.toContain('fab-lane');
    expect(h).toMatch(SECTIONS);
    expect(h).toContain('id="rmh-prepaint"');
    expect(h.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').length).toBeGreaterThan(2000);
  });

  it('an ordinary page of the app still boots it', async () => {
    // One Rust does not draw yet (web-rs/crates/pages/registry/src/lib.rs).
    const h = await html('/discord');
    expect(moduleScripts(h).length).toBeGreaterThan(0);
    // The app's links are client-side navigations: no speculation rules (see __root.tsx).
    expect(h).not.toContain('type="speculationrules"');
    expect(modulePreloads(h).length).toBeGreaterThan(0);
  });

  it('an ordinary page under the site shell keeps its normal shell: the cookie banner, and the link to the sections page', async () => {
    const h = await html('/news');
    expect(h).toContain('data-floating="cookie"');
    expect(h).toMatch(SECTIONS);
    expect(h).toContain('fab-lane');
  });
});
