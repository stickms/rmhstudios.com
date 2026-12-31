/**
 * The endpoints that the API in Rust (web-rs/crates/api) has, read from its source. The comparison with Node
 * (testing/integration/rust-api.test.ts) and `api-left.mjs` both ask here, so neither misses what the other sees.
 */
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const CRATE = join(import.meta.dirname, '../../web-rs/crates/api/src');

/**
 * What registers an endpoint: `endpoint` itself, `v1` of the developer API (developer.rs), and in exchange.rs
 * `exchange`, with `passing` and `of_symbol`, which are reads and name no method. A new helper needs its name here. `path` is what
 * a helper calls its own argument.
 */
const WITH_METHOD = /\b(?:endpoint(?:::<[^(]*>)?|v1|exchange)\(\s*Method::(\w+),\s*(?:"([^"]+)"|(?!path\b)(\w+))/g;
const READS = /\b(?:passing|of_symbol)\(\s*"([^"]+)"/g;

/**
 * `GET /api/viewer` for each in `source`. The path may have a name: `let marks = "/api/…";`.
 *
 * @param {string} source
 */
export function endpointsIn(source) {
  const named = new Map(
    [...source.matchAll(/\b(?:let|const) (\w+)(?:: &str)? = "(\/api\/[^"]+)";/g)].map(([, id, path]) => [id, path]),
  );
  return [
    ...[...source.matchAll(WITH_METHOD)].map(([, method, path, id]) => `${method} ${path ?? named.get(id) ?? id}`),
    ...[...source.matchAll(READS)].map(([, path]) => `GET ${path}`),
  ];
}

/** Every endpoint that is written, those in `unproven()` too. developer.rs has the document of the developer API. */
export const rustEndpoints = () =>
  globSync(['endpoints/**/*.rs', 'developer.rs'], { cwd: CRATE }).flatMap((file) =>
    endpointsIn(readFileSync(join(CRATE, file), 'utf8')),
  );

/** Written and not compared with Node, which goes on answering them: `UNPROVEN` in endpoints/mod.rs. */
export function unproven() {
  const list = /const UNPROVEN[^=]*= &\[([^\]]*)\]/.exec(readFileSync(join(CRATE, 'endpoints/mod.rs'), 'utf8'));
  if (!list) throw new Error('endpoints/mod.rs has no UNPROVEN');
  return [...list[1].matchAll(/"([^"]+)"/g)].map(([, name]) => name);
}
