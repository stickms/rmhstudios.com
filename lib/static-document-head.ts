/**
 * What a static document (lib/static-document.ts) puts in its head. Text alone, with no React in it: the Rust server
 * takes it through the bridge (scripts/web-rs/bridge.ts), which has to outlive React.
 */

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
