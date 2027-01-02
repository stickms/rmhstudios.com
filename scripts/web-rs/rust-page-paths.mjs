/**
 * The address of every page `rmh-web` draws from `PAGES`, read from the Rust source: those written out in
 * `crates/ui/src/pages/mod.rs`, those it names as `<module>::<NAME>`, and the pages of `crates/med`.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const PAGES = 'web-rs/crates/ui/src/pages';
const MED = 'web-rs/crates/med/src/pages.rs';

/** The text of `name: &[Page] = &[ … ];`. */
function list(source, name) {
  const from = source.indexOf(`pub static ${name}: &[Page] = &[`);
  const to = source.indexOf('\n];', from);
  if (from < 0 || to < 0) throw new Error(`no list ${name}`);
  return source.slice(from, to);
}

/** The first address after `pub const NAME`, or after a macro's `(NAME,`, up to the next declaration. */
function pathOf(source, name) {
  const at = new RegExp(`(?:pub(?:\\([a-z]+\\))? const ${name}\\b|\\w+!\\(\\s*${name},)`).exec(source);
  const rest = at && source.slice(at.index + at[0].length);
  return rest && /"(\/[^"]*)"/.exec(rest.split(/\n(?:pub |\w+!\()/)[0])?.[1];
}

/** Throws on a page whose address cannot be read, so that none is left out in silence. */
export function rustPages(root = '.') {
  const read = (path) => readFileSync(join(root, path), 'utf8');
  const source = list(read(`${PAGES}/mod.rs`), 'PAGES');
  const written = [...source.matchAll(/^ {8}path: "([^"]+)"/gm)].map((m) => m[1]);
  const files = readdirSync(join(root, PAGES), { recursive: true }).filter((file) => file.endsWith('.rs'));
  const named = [...source.matchAll(/^ {4}([a-z_]+)::([A-Z_\d]+),$/gm)].map(([, module, name]) => {
    const own = files.filter((file) => file === `${module}.rs` || file.startsWith(`${module}/`));
    const path = own.map((file) => pathOf(read(`${PAGES}/${file}`), name)).find(Boolean);
    if (!path) throw new Error(`no address found for the page ${module}::${name}`);
    return path;
  });
  const entries = source.match(/^ {4}(?:Page \{|[a-z_]+::[A-Z_\d]+,)$/gm)?.length ?? 0;
  if (written.length + named.length !== entries)
    throw new Error(`${entries} pages in PAGES, ${written.length + named.length} addresses read`);
  const med = [...list(read(MED), 'PAGES').matchAll(/page!\("([^"]+)"/g)].map((m) => m[1]);
  if (!med.length) throw new Error(`no pages read from ${MED}`);
  return [...written, ...named, ...med];
}
