import { createFileRoute } from '@tanstack/react-router';
import RmhFashionLayout, { FashionErrorRoute, FashionNotFoundRoute } from '@/components/rmhfashion/site/Layout';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import houseCss from '@/components/rmhfashion/site/fashion-house.css?url';
// Instrument Serif (display) and Newsreader (text, capitals, figures) are self-hosted (app/fonts/rmh-fashion.css) for
// the whole microsite; the Latin files of Instrument Serif roman and Newsreader roman are preloaded because every
// first screen is set in them. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-fashion.css?url';
import instrumentLatin from '@/app/fonts/vendor/@fontsource/instrument-serif/files/instrument-serif-latin-400-normal.woff2?url';
import newsreaderLatin from '@/app/fonts/vendor/@fontsource-variable/newsreader/files/newsreader-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Fashion is its own site and ignores the site's Day and Night editions. One scheme (docs/superpowers/specs/
// 2026-12-07-fashion-site-scheme.md): the house frame (fashion-house.css: site tokens, woven-label nav, pattern-piece
// menu, care-label footer, status pages) is shared; each page links its own sheet from its route. It writes no
// `theme-color`.
export const Route = createFileRoute('/rmh-fashion')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Fashion' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(instrumentLatin),
      preloadFont(newsreaderLatin),
      { rel: 'stylesheet', href: vfxCss },
      { rel: 'stylesheet', href: houseCss },
    ],
  }),
  // A failed load or an unknown address stays inside the maison. (lazyRouteComponent raced hydration here, so the
  // layout is a static import like the other microsites'; the pages themselves are split by the route plugin.)
  component: RmhFashionLayout,
  errorComponent: FashionErrorRoute,
  notFoundComponent: FashionNotFoundRoute,
});
