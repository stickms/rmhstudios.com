/**
 * From a page React draws to one Rust draws (docs/web-rs.md, "Page moves"). The router would show React's version of that
 * page, which has not had its new design. So a link to it loads the document. Once the page on screen is Rust's, moves
 * are its own business (web-rs/crates/client/pages.js), and this never runs there.
 */
import type { AnyRouter } from '@tanstack/react-router';
import { orFallback } from '@/lib/errors/settle';
import { isRustOnly } from '@/lib/rust-only/roots';

interface Lists {
  languages: string[];
  pages: string[];
  members: string[];
  visitors: string[];
}

/** Whether Rust draws `path`, with or without a language in front. pages.js has the same rule, held equal by a test. */
export function drawnByRust(path: string, patterns: readonly string[], languages: readonly string[]): boolean {
  const named = new RegExp(`^/(?:${languages.join('|')})(?=/|$)`).exec(path);
  const parts = (named ? path.slice(named[0].length) || '/' : path).split('/');
  return patterns.some((pattern) => {
    const of = pattern.split('/');
    // `*name`, last, is all that is left.
    const rest = of[of.length - 1]?.[0] === '*';
    return (
      (rest ? parts.length >= of.length : of.length === parts.length) &&
      of.every((part, i) => (part[0] === ':' || part[0] === '*' ? !!parts[i] : part === parts[i]))
    );
  });
}

/** What a plain press on a link means to do: another page of this site, or nothing for us. */
export function pressed(event: MouseEvent, here: URL): URL | undefined {
  if (event.defaultPrevented || event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
    return;
  const link = (event.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
  // An SVG's link has another kind of `href`.
  if (!link || typeof link.href !== 'string' || link.hasAttribute('download')) return;
  if (link.target && link.target !== '_self') return;
  const url = new URL(link.href, here);
  // Tabs and filters of a page Rust has just left to React stay with the page that is there.
  if (url.origin !== here.origin || url.pathname === here.pathname) return;
  return url;
}

/**
 * A move by code (`router.navigate`, the command palette) to a page that React has no version of loads the document.
 * With no Rust server in front, as in `pnpm dev`, that is a 404.
 */
export function leaveForRustOnly(router: AnyRouter): void {
  router.subscribe('onBeforeNavigate', ({ toLocation, pathChanged }) => {
    if (pathChanged && isRustOnly(toLocation.pathname)) window.location.assign(toLocation.publicHref);
  });
}

/** Asks for the lists once and follows links from then on. Without Rust in front there is no list, and no change. */
export async function followToRustPages(router: AnyRouter): Promise<void> {
  leaveForRustOnly(router);
  const answer = await orFallback(fetch('/assets/rs/pages.json'), null, {
    source: 'rust-pages',
  });
  if (!answer?.ok) return;
  const { languages, pages, members, visitors } = (await answer.json()) as Lists;
  const patterns = [...pages, ...members, ...visitors];
  // On the window, before React's own listener, which leaves a press alone that is already taken. The globe's still hears it.
  window.addEventListener(
    'click',
    (event) => {
      const url = pressed(event, new URL(location.href));
      if (!url) return;
      // A call lives in this document (lib/call/store.ts, lib/groupcall/store.ts).
      if (['data-on-call', 'data-in-room'].some((name) => document.documentElement.hasAttribute(name))) return;
      if (!drawnByRust(url.pathname, patterns, languages)) return;
      event.preventDefault();
      // Through the router, which first asks a page with unsaved changes.
      void router.navigate({
        href: url.pathname + url.search + url.hash,
        reloadDocument: true,
      });
    },
    true,
  );
}
