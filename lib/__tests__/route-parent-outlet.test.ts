import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

// TanStack's flat routes nest `songs.$id.edit.tsx` under `songs.$id.tsx`. A parent with a component and no
// <Outlet /> swallows its children: the URL changes and the parent keeps rendering. (The RMH Music editor
// was unreachable this way.) Make the parent an index route, or render the Outlet.
const ROUTES = join(import.meta.dirname, '../../app/routes');

function files(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(join(dir, e.name)) : e.name.endsWith('.tsx') ? [join(dir, e.name)] : [],
  );
}

describe('route parents render their children', () => {
  const all = files(ROUTES);
  const names = new Set(all.map((f) => f.slice(0, -'.tsx'.length)));
  const parents = all.filter((f) => {
    const base = f.slice(0, -'.tsx'.length);
    if (base.endsWith('.index') || base.endsWith('_layout') || /\/(__root|route)$/.test(base)) return false;
    return [...names].some((n) => n.startsWith(`${base}.`) && n !== base);
  });

  it('every route with children renders an Outlet', () => {
    const offenders = parents
      .filter((file) => {
        const src = readFileSync(file, 'utf8');
        return /component:/.test(src) && !/Outlet|redirect\(/.test(src);
      })
      .map((file) => relative(ROUTES, file));
    expect(offenders).toEqual([]);
  });
});
