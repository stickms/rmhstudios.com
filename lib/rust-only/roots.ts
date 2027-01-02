/**
 * The sites whose pages only the Rust server draws (`web-rs/`): their React version is gone. `is_rust_only` in
 * `web-rs/crates/server/src/main.rs` has the same list, held equal by a test, and `sheets.ts` beside this file names the
 * stylesheets and faces the Vite build makes for them.
 */
export const RUST_ONLY = ['/rmh-pmc', '/rmh-capital', '/rmh-datacenter'] as const;

/** Whether a path, without a language in front, is of such a site. */
export function isRustOnly(path: string): boolean {
  return RUST_ONLY.some((root) => path === root || path.startsWith(`${root}/`));
}
