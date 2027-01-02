/** The pages only Rust draws: one list in two languages, and stylesheets for each. */
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

import { rustPages } from '../../../scripts/web-rs/rust-page-paths.mjs';
import { RUST_ONLY, isRustOnly } from '../roots';
import { RUST_ONLY_SHEETS } from '../sheets';

describe('the sites only Rust draws', () => {
  it('are the same in the server', () => {
    const source = readFileSync('web-rs/crates/server/src/main.rs', 'utf8');
    const body = /fn is_rust_only\(path: &str\) -> bool \{\n\s*\[([^\]]+)\]/.exec(source)?.[1] ?? '';
    expect([...body.matchAll(/"([^"]+)"/g)].map((m) => m[1])).toEqual([...RUST_ONLY]);
  });

  it('each have pages in Rust', () => {
    const pages = rustPages().filter(isRustOnly);
    for (const root of RUST_ONLY) expect(pages, root).toContain(root);
  });

  it('have stylesheets, from a route or from the list, and the list names no other page', () => {
    expect(Object.keys(RUST_ONLY_SHEETS).filter((route) => !isRustOnly(route))).toEqual([]);
    for (const root of RUST_ONLY)
      if (!existsSync(`app/routes/_site${root}.tsx`))
        expect(RUST_ONLY_SHEETS[root]?.sheets?.length, root).toBeGreaterThan(0);
  });
});
