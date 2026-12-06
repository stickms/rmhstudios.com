import { createFileRoute } from '@tanstack/react-router';
import RmhFashionLayout, { FashionErrorRoute, FashionNotFoundRoute } from '@/components/rmhfashion/site/Layout';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import fashionCss from '@/components/rmhfashion/site/rmh-fashion.css?url';
// Italiana, Great Vibes and Newsreader are self-hosted (app/fonts/rmh-fashion.css); Italiana's Latin file is
// preloaded because every first screen is set in it. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-fashion.css?url';
import italianaLatin from '@/app/fonts/vendor/@fontsource/italiana/files/italiana-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Fashion is its own site: a light "Versailles atelier" palette that ignores the site's Day and Night
// editions, its own nav, footer, menu and status pages, and one stylesheet for every page, so in-site navigation
// never waits for a sheet. It writes no `theme-color`.
export const Route = createFileRoute('/rmh-fashion')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Fashion' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(italianaLatin), { rel: 'stylesheet', href: vfxCss }, { rel: 'stylesheet', href: fashionCss }],
  }),
  // A failed load or an unknown address stays inside the maison. (lazyRouteComponent raced hydration here, so the
  // layout is a static import like the other microsites'; the pages themselves are split by the route plugin.)
  component: RmhFashionLayout,
  errorComponent: FashionErrorRoute,
  notFoundComponent: FashionNotFoundRoute,
});
