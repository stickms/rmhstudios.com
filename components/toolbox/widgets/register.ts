/**
 * The libraries of the tools Rust draws (web-rs/crates/ui/src/browser/toolbox/). Each file beside this one is a widget
 * of the island build (vite.islands.config.ts): the page loads it when a reader first needs the library, and calls what
 * it registered here by name (`browser/toolbox/kit.rs`, `library`). No React, no words and no DOM of the page in them:
 * values in, values out.
 */
export type ToolLibrary = Record<string, (...args: never[]) => unknown>;

export function register(name: string, library: ToolLibrary): void {
  const held = window as Window & { __rmhTools?: Record<string, ToolLibrary> };
  (held.__rmhTools ??= {})[name] = library;
}
