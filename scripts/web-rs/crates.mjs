/**
 * Where the Rust web server's pages and endpoints are. Each part of the site has a crate of its own
 * (`web-rs/crates/pages/<area>`, `web-rs/crates/endpoints/<area>`), and the list of them all is in the `registry` beside
 * those. What reads the source asks here, so that a file may move from one area to another.
 */
import { globSync } from 'node:fs';
import { join } from 'node:path';

const ROOT = join(import.meta.dirname, '../..');

/** `PAGES`: every page with its address. */
export const PAGE_LIST = 'web-rs/crates/pages/registry/src/lib.rs';
/** `all()`: every endpoint, and `UNPROVEN`. */
export const ENDPOINT_LIST = 'web-rs/crates/endpoints/registry/src/lib.rs';

/**
 * The files of every area: `name` is the path inside its crate (`research/cite.rs`), `path` the one from the root.
 *
 * @param {'pages' | 'endpoints'} kind
 * @returns {{ name: string; path: string }[]}
 */
export function areaFiles(kind, root = ROOT) {
  const files = globSync(`web-rs/crates/${kind}/*/src/**/*.rs`, { cwd: root }).map((file) => file.replaceAll('\\', '/'));
  if (!files.length) throw new Error(`no Rust files of ${kind}`);
  return files.sort().map((path) => ({ name: path.split('/src/').slice(1).join('/src/'), path }));
}

/**
 * The one file of this name, whichever area has it.
 *
 * @param {'pages' | 'endpoints'} kind
 * @param {string} name
 */
export function areaFile(kind, name) {
  const found = areaFiles(kind).filter((file) => file.name === name);
  if (found.length !== 1) throw new Error(`${found.length} files named ${name} in ${kind}`);
  return found[0].path;
}
