import { existsSync, globSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { describe, expect, it } from 'vitest';

/**
 * The Dockerfile's Rust stages copy the crates they compile and no others, so that an edit to another crate finds them
 * cached. Forgetting one does not fail the build: cargo-chef's empty stub is compiled in its place.
 */
const ROOT = resolve(__dirname, '../../..');
const CRATES = join(ROOT, 'web-rs/crates');
const read = (path: string) => readFileSync(join(ROOT, path), 'utf8');

/** Each crate's folder, by package name, with the folders it depends on (not for its tests alone). */
const manifests = new Map(
  globSync('web-rs/crates/{*,pages/*,endpoints/*}/Cargo.toml', { cwd: ROOT }).map((path) => {
    const text = read(path);
    const folder = join(ROOT, dirname(path));
    const sections = text.split(/^(?=\[)/m).filter((part) => /^\[(?:target\..*\.)?(?:build-)?dependencies/.test(part));
    const needs = sections.flatMap((part) =>
      [...part.matchAll(/\bpath = "([^"]+)"/g)].map((m) => resolve(folder, m[1]!)),
    );
    return [/^name = "([^"]+)"/m.exec(text)![1]!, { folder, needs }] as const;
  }),
);

/** The folders in `web-rs/crates` that the packages need. `pages` and `endpoints` hold a crate for each area, copied as one. */
function closure(packages: string[]): string[] {
  const seen = new Set<string>();
  const visit = (folder: string) => {
    if (seen.has(folder)) return;
    seen.add(folder);
    for (const { folder: own, needs } of manifests.values()) if (own === folder) needs.forEach(visit);
  };
  for (const name of packages) visit(manifests.get(name)!.folder);
  return [...new Set([...seen].map((folder) => relative(CRATES, folder).split(sep)[0]!))].sort();
}

/** A stage's instructions, those of the stages of this Dockerfile it starts from in front. */
function stage(name: string): string {
  const match = new RegExp(`^FROM (\\S+) AS ${name}\\n([\\s\\S]*?)(?=^FROM )`, 'm').exec(read('Dockerfile'));
  return match ? `${stage(match[1]!)}${match[2]!}` : '';
}
const copied = (name: string) =>
  [...stage(name).matchAll(/^COPY web-rs\/crates\/([\w-]+) /gm)].map((m) => m[1]!).sort();

describe('the image’s Rust stages', () => {
  it.each([
    ['rust-builder', ['site-server']],
    ['rust-client', ['site-client']],
    ['rust-services', ['site-crossing', 'site-jobs', 'rmhbox-server', 'site-tube', 'live-hub']],
  ])('%s copies exactly the crates it compiles', (name, packages) => {
    expect(copied(name)).toEqual(closure(packages));
    expect(stage(name)).not.toMatch(/^COPY (--exclude=\S+ )*web-rs\/crates /m);
    for (const crate of copied(name)) expect(existsSync(join(CRATES, crate)), crate).toBe(true);
  });
});
