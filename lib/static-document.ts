/**
 * Static documents: pages whose first load ships no JavaScript.
 *
 * A route opts in with `staticData: { staticDocument: true }`. When the server
 * renders such a route as the document (a first load, a reload, a link from
 * another site), the root drops everything that boots the client app: the
 * entry module, its modulepreloads and the router's `<Scripts />` (the
 * hydration bootstrap, the dehydrated state and scroll restoration). The inline
 * pre-paint script and the JSON-LD stay, so the page keeps its edition, its
 * locale direction and its structured data. Links are plain `<a href>`, so
 * leaving the page is an ordinary navigation into the full app.
 *
 * Reaching the same route by client-side navigation is unchanged: the app is
 * already running and renders it like any other page.
 *
 * Only a page that reads the same with scripting off may opt in: no control
 * that needs a handler, no content fetched after mount. Two small inline
 * scripts the router writes into the stream (scroll restoration and its
 * dehydrated state, about 2 KB) stay; without the app they do nothing.
 * testing/integration/static-documents.test.ts finds every opted-in route,
 * fetches it from the built server and fails on any module script or
 * modulepreload.
 */
import { useMatches } from '@tanstack/react-router';

declare module '@tanstack/react-router' {
  interface StaticDataRouteOption {
    /**
     * Server-render this route as a document with no client JavaScript (lib/static-document.ts).
     * `'by-loader'`: only for a request whose loader says so (`staticDocument: true` in its data), and only in the server
     * render. A Log is served this way for signed-out readers, with a small island for its interactive parts
     * (lib/blog/static-article.ts); a signed-in one, and a client navigation, get the app.
     */
    staticDocument?: boolean | 'by-loader';
  }
}

/**
 * True only for the SERVER RENDER of a static document: the HTML a browser receives that boots no app, so nothing in it
 * can ever respond to a press. The shell draws controls that need script (the cookie banner, the "back to top" button, the
 * globe that opens the navigation); on such a page they would be buttons that do nothing, a banner that can never be
 * dismissed and a menu that cannot open. This says to draw their no-script form, or nothing, instead.
 *
 * It is false for a static route reached by in-app navigation: the app is running there and every control works, so the
 * shell must stay exactly as it is. `import.meta.env.SSR` is what tells the two apart; a static document is never
 * hydrated, so no client render ever has to agree with this.
 */
export function useIsBareDocument(): boolean {
  const staticDocument = useIsStaticDocument();
  return import.meta.env.SSR && staticDocument;
}

/** True while the matched routes include a static document. */
export function useIsStaticDocument(): boolean {
  return useMatches({
    select: (matches) =>
      matches.some(
        (m) =>
          m.staticData?.staticDocument === true ||
          // Server render only: the browser never hydrates such a page, and a client navigation to the same route runs
          // the app as usual.
          (import.meta.env.SSR &&
            m.staticData?.staticDocument === 'by-loader' &&
            (m.loaderData as { staticDocument?: boolean } | undefined)?.staticDocument === true),
      ),
  });
}

/**
 * Speculation rules for a static document: prefetch the next page on a hover or
 * a tap-hold ("moderate" eagerness).
 *
 * The 2026-11-09 removal of site-wide speculation rules was right for the app
 * (root `__root.tsx`): every link there is a router `<Link>` whose click is a
 * client-side navigation that never requests the document, so a prefetched
 * document was thrown away. A static document is the opposite case. It boots no
 * router, its links are plain `<a href>`, and a click is a real document load,
 * which is exactly what the prefetch warms.
 *
 * `prefetch`, not `prerender`: the destination is usually the full React app,
 * and a prerender would hydrate it in the background on the visitor's CPU.
 * `/api/` is excluded because some GET handlers have effects. The browser
 * itself stands down on Save-Data and slow connections. The tag is emitted
 * for the server render only (`__root.tsx`), so the live app never carries it.
 */
export const STATIC_DOCUMENT_SPECULATION_RULES = JSON.stringify({
  prefetch: [
    {
      where: {
        and: [
          { href_matches: '/*' },
          { not: { href_matches: ['/api/*', '/logout*', '/_serverFn/*'] } },
          { not: { selector_matches: '[rel~="nofollow"], [download], [target="_blank"]' } },
        ],
      },
      eagerness: 'moderate',
    },
  ],
});

/**
 * Cross-document view transitions between static documents: moving from one to
 * another cross-fades instead of flashing blank. Both documents must opt in,
 * so this only ever animates static page to static page. Under the site's
 * Still motion setting (`html[data-jelly-motion='still']`, set by the pre-paint
 * script) the transition runs with no animation: the next page is simply there.
 */
export const STATIC_DOCUMENT_VIEW_TRANSITION_CSS =
  "@view-transition{navigation:auto}html[data-jelly-motion='still']::view-transition-group(*),html[data-jelly-motion='still']::view-transition-old(*),html[data-jelly-motion='still']::view-transition-new(*){animation:none}";
