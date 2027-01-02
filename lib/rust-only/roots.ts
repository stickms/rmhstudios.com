/**
 * The pages, with all below them, that only the Rust server draws (`web-rs/`): their React version is gone. `is_rust_only`
 * in `web-rs/crates/server/src/main.rs` has the same list, held equal by a test. A site with no route left has its
 * stylesheets and faces in `sheets.ts` beside this file; `/predictions` keeps an empty route in the site's shell.
 */
export const RUST_ONLY = ['/rmh-pmc', '/rmh-capital', '/rmh-datacenter', '/predictions'] as const;

/** Whether a path, without a language in front, is of such a site. */
export function isRustOnly(path: string): boolean {
  return RUST_ONLY.some((root) => path === root || path.startsWith(`${root}/`));
}
