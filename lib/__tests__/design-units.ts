import { existsSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

/**
 * Design units: the shared definition behind the design gates (design-references.test.ts, type-ratchet.test.ts).
 * Holds no test. Listings below describe the repo as of 2026-12-08.
 *
 * A design unit is one product with one look: a game, an app or a microsite. It is named by a key `<name>` and is
 *   (a) every directory `features/<name>/`;
 *   (b) every directory `components/<name>/` that has a top-level route: `app/routes/<name>.tsx`, the directory
 *       `app/routes/<name>/`, or a flat route file `app/routes/<name>.*.tsx` or `app/routes/<name>_.*.tsx`;
 *   (c) every entry of ROUTE_UNITS below, for a microsite whose component folder name differs from its route.
 *
 * A folder `features/<route>/` named after a route that a ROUTE_UNITS entry of another name lists is that unit's, as
 * `features/portal` is `sp-game`'s.
 *
 * A unit's files are the `.css`, `.tsx` and `.ts` files under its directories and its route files
 * (`app/routes/<name>.tsx`, `app/routes/<name>/**`, `app/routes/<name>.*.tsx`, `app/routes/<name>_.*.tsx`).
 * `*.test.*`, `__tests__` and `node_modules` are skipped. Entries with the same name merge.
 * A unit's `dirs` are the repo-relative directories that hold its code. A REFERENCES.md goes in one of them.
 *
 * A new microsite whose component folder name differs from its route name is not found by (a) or (b). Add it to
 * ROUTE_UNITS, or its code escapes the design gates. Check with `ls components` against `ls app/routes` when you add
 * either.
 */

/**
 * A unit whose folders cannot be found by name. `routes` defaults to `[name]`. `components` names folders under
 * components/.
 */
type RouteUnit = { name: string; routes?: string[]; components: string[] };

export const ROUTE_UNITS: RouteUnit[] = [
  // Microsites whose component folder is spelled differently from the route.
  { name: 'rmh-fashion', components: ['rmhfashion'] },
  { name: 'tf2', components: ['tf2-hud', 'tf2-game'] },
  { name: 'csgo', components: ['csgo-game'] },
  { name: 'kaikaidebtcounter', components: ['kaikai-debt'] },
  { name: 'daily', components: ['daily-puzzles'] },
  // The games hub: its own full-screen shell over components/steam (store and library) and components/games.
  { name: 'games', components: ['steam', 'games'] },
  // Full-screen microsite with its own folder, spread over a route directory and a layout route; components/rmhtech
  // is used by no other route.
  { name: 'adaptive-intelligence', components: ['rmhtech'] },
  // Portal and Half-Life 2 are two routes over one single-player shell, components/sp-game, used by no other route.
  { name: 'sp-game', routes: ['portal', 'half-life-2'], components: ['sp-game'] },
  // A standalone statement page that renders components/blm and nothing else.
  { name: 'black-lives-matter', components: ['blm'] },
  // RMH Med Schools lives in features/medschools; its routes are served under /med.
  { name: 'medschools', routes: ['med'], components: [] },
  // The two hubs (/ventures, /services) are _site pages over one folder, components/hubs; their route files sit under
  // app/routes/_site/ (the services directory is walked; ventures.tsx is a single file and holds no type).
  { name: 'hubs', routes: ['_site/services'], components: ['hubs'] },
  // Deliberately absent: strategies, discord and sohumbum2 build on site primitives or other units and have no folder
  // of their own; controller.$code and the rest of party's routes share components/party, which is no product.
];

export type DesignUnit = {
  name: string;
  /** Repo-relative directories that hold the unit's code (features/<n>, components/<n>). REFERENCES.md lives here. */
  dirs: string[];
  /** Repo-relative `.css`/`.tsx`/`.ts` files of the unit, directories and routes, sorted. */
  files(): string[];
};

function subdirs(root: string, rel: string): string[] {
  const abs = join(root, rel);
  if (!existsSync(abs)) return [];
  return readdirSync(abs).filter((n) => statSync(join(abs, n)).isDirectory());
}

function walk(root: string, rel: string, out: string[]): void {
  const abs = join(root, rel);
  if (!existsSync(abs)) return;
  for (const name of readdirSync(abs)) {
    if (name === '__tests__' || name === 'node_modules') continue;
    const child = `${rel}/${name}`;
    if (statSync(join(root, child)).isDirectory()) walk(root, child, out);
    else if (/\.(css|tsx|ts)$/.test(name) && !/\.test\./.test(name)) out.push(child);
  }
}

export function designUnits(root: string): DesignUnit[] {
  const routeEntries = existsSync(join(root, 'app/routes')) ? readdirSync(join(root, 'app/routes')) : [];
  const isFlatRoute = (name: string, entry: string) =>
    entry.startsWith(`${name}.`) || entry.startsWith(`${name}_.`) ? entry.endsWith('.tsx') : false;
  const hasRoute = (name: string) =>
    routeEntries.some(
      (e) =>
        e === `${name}.tsx` ||
        isFlatRoute(name, e) ||
        (e === name && statSync(join(root, 'app/routes', e)).isDirectory()),
    );

  const acc = new Map<string, { components: Set<string>; routes: Set<string>; feature: boolean }>();
  const entry = (name: string) => {
    if (!acc.has(name)) acc.set(name, { components: new Set(), routes: new Set([name]), feature: false });
    return acc.get(name)!;
  };

  const ownerOf = (folder: string) => ROUTE_UNITS.find((u) => u.routes?.includes(folder))?.name ?? folder;
  const features = subdirs(root, 'features');
  for (const name of features) entry(ownerOf(name)).feature = true;
  for (const name of subdirs(root, 'components')) if (hasRoute(name)) entry(name).components.add(name);
  for (const u of ROUTE_UNITS) {
    const e = entry(u.name);
    if (u.routes) {
      e.routes.delete(u.name);
      u.routes.forEach((r) => e.routes.add(r));
    }
    u.components.forEach((c) => e.components.add(c));
  }
  // A feature may also have components/<name> beside it.
  for (const [name, e] of acc) if (e.feature && existsSync(join(root, `components/${name}`))) e.components.add(name);

  return [...acc.entries()]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([name, e]) => {
      const dirs = [
        ...features.filter((folder) => ownerOf(folder) === name).map((folder) => `features/${folder}`),
        ...[...e.components].sort().map((c) => `components/${c}`),
      ].filter((d) => existsSync(join(root, d)));
      return {
        name,
        dirs,
        files() {
          const out: string[] = [];
          for (const d of dirs) walk(root, d, out);
          for (const r of [...e.routes].sort()) {
            walk(root, `app/routes/${r}`, out);
            for (const f of routeEntries) {
              if ((f === `${r}.tsx` || isFlatRoute(r, f)) && !/\.test\./.test(f)) out.push(`app/routes/${f}`);
            }
          }
          return [...new Set(out)].sort();
        },
      };
    });
}
