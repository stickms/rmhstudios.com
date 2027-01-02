// @vitest-environment node
import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { isRustOnly } from '@/lib/rust-only/roots';
import { VERTICALS } from '@/lib/verticals';
import { rustPages } from '../../../../scripts/web-rs/rust-page-paths.mjs';
import { IDLE_STILL_SECTIONS, IDLE_SUPPRESSED_PATHS } from '../../engine/constants';
import { idleRouteAllowed } from '../routes';

describe('idleRouteAllowed', () => {
  it.each(IDLE_SUPPRESSED_PATHS)('refuses %s and a child of it, inside and outside the shell', (p) => {
    for (const inShell of [true, false]) {
      expect(idleRouteAllowed(p, inShell)).toBe(false);
      expect(idleRouteAllowed(`${p}/x`, inShell)).toBe(false);
    }
  });

  it('matches whole segments only', () => {
    // '/med/asking' is under '/med' (a still section) but not under the suppressed '/med/ask'.
    expect(idleRouteAllowed('/med/asking', false)).toBe(true);
    expect(idleRouteAllowed('/med/ask', false)).toBe(false);
    expect(idleRouteAllowed('/med/asking', true)).toBe(true);
    expect(idleRouteAllowed('/gamesx', false)).toBe(false);
  });

  it('reads a path in any letter case, as the router does', () => {
    expect(idleRouteAllowed('/CANVAS', true)).toBe(false);
    expect(idleRouteAllowed('/Lights-Out/new', true)).toBe(false);
    expect(idleRouteAllowed('/Mjify', false)).toBe(false);
    expect(idleRouteAllowed('/Games/store', false)).toBe(true);
    expect(idleRouteAllowed('/MED/Ask', false)).toBe(false);
  });

  it('allows shell pages when inside the shell only', () => {
    expect(idleRouteAllowed('/help', true)).toBe(true);
    expect(idleRouteAllowed('/', true)).toBe(true);
    expect(idleRouteAllowed('/help', false)).toBe(false);
  });

  it.each(IDLE_STILL_SECTIONS)('allows the still section %s and a child of it outside the shell', (p) => {
    expect(idleRouteAllowed(p, false)).toBe(true);
    expect(idleRouteAllowed(`${p}/child`, false)).toBe(true);
  });

  it('allows named children of still sections', () => {
    expect(idleRouteAllowed('/games/store', false)).toBe(true);
    expect(idleRouteAllowed('/rmh-capital/portfolio', false)).toBe(true);
  });

  it.each(['/balatro', '/hearthworks', '/tf2/play', '/daily/alibi', '/rmhbox'])(
    'refuses the game route %s outside the shell',
    (p) => {
      expect(idleRouteAllowed(p, false)).toBe(false);
    },
  );
});

// Every listed path names a route that exists, so a renamed or removed route does not leave a dead entry.
const ROUTE_ROOTS = ['app/routes', 'app/routes/_site'];

function routeSegmentLists(): string[][] {
  const lists: string[][] = [];
  const walk = (dir: string, prefix: string[], isRoot: boolean) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      if (entry.isDirectory()) {
        // The _site layout directory is its own root, not a segment.
        if (isRoot && entry.name === '_site') continue;
        const segs = entry.name.split('.').map((s) => s.replace(/_$/, ''));
        lists.push([...prefix, ...segs]);
        walk(path.join(dir, entry.name), [...prefix, ...segs], false);
      } else if (/\.tsx?$/.test(entry.name)) {
        const segs = entry.name
          .replace(/\.tsx?$/, '')
          .split('.')
          .map((s) => s.replace(/_$/, ''))
          .filter((s) => s !== 'index');
        lists.push([...prefix, ...segs]);
      }
    }
  };
  for (const root of ROUTE_ROOTS) walk(path.resolve(process.cwd(), root), [], root === 'app/routes');
  return lists;
}

describe('route lists name real routes', () => {
  const routes = routeSegmentLists();
  const exists = (p: string) => {
    if (isRustOnly(p)) return rustPages().includes(p);
    const want = p.split('/').filter(Boolean);
    return routes.some((segs) => want.every((s, i) => segs[i] === s));
  };
  const listed = [...IDLE_STILL_SECTIONS, ...IDLE_SUPPRESSED_PATHS.filter((p) => p !== '/mjify')];

  it.each(listed)('%s exists under app/routes, or in Rust alone', (p) => {
    expect(exists(p)).toBe(true);
  });

  it('/mjify exists under the site shell', () => {
    expect(fs.existsSync(path.resolve(process.cwd(), 'app/routes/_site/mjify.tsx'))).toBe(true);
  });
});

// A site the Services or Ventures hub links to takes part. A redesign that gives one a layout of its own takes it out of
// the site shell (RMH Homes, December 2026), and it then has to be a still section.
describe("the hubs' sites take part", () => {
  // The hub's listings live in components/hubs/identities.ts (SERVICES), which the route renders.
  const identities = fs.readFileSync(path.resolve(process.cwd(), 'components/hubs/identities.ts'), 'utf8');
  const services = identities.slice(
    identities.indexOf('export const SERVICES'),
    identities.indexOf('export const CHIP_FACE'),
  );
  const linked = [...services.matchAll(/href: '(\/[\w-]+)'/g)].map((m) => m[1]!);
  const sites = [...new Set([...linked, ...VERTICALS.map((v) => v.base)])];
  const inShell = (p: string) =>
    ['', '.tsx'].some((end) => fs.existsSync(path.resolve(process.cwd(), `app/routes/_site${p}${end}`)));

  it("finds the Services hub's links", () => {
    expect(linked.length).toBeGreaterThanOrEqual(5);
  });

  it.each(sites)('%s', (p) => {
    expect(idleRouteAllowed(p, inShell(p))).toBe(true);
  });
});
