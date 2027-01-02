/**
 * The endpoints that the API in Rust (web-rs/crates/endpoints) has, read from its source. The comparison with Node
 * (testing/integration/rust-api.test.ts) and `api-left.mjs` both ask here, so neither misses what the other sees.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ENDPOINT_LIST, areaFiles } from './crates.mjs';

const read = (file) => readFileSync(join(import.meta.dirname, '../..', file), 'utf8');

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
  [...areaFiles('endpoints').map(({ path }) => path), 'web-rs/crates/api/src/developer.rs'].flatMap((file) =>
    endpointsIn(read(file)),
  );

/** Written and not compared with Node, which goes on answering them: `UNPROVEN` in the endpoints' registry. */
export function unproven() {
  const list = /const UNPROVEN[^=]*= &\[([^\]]*)\]/.exec(read(ENDPOINT_LIST));
  if (!list) throw new Error(`${ENDPOINT_LIST} has no UNPROVEN`);
  return [...list[1].matchAll(/"([^"]+)"/g)].map(([, name]) => name);
}
