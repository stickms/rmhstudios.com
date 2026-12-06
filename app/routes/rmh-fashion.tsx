import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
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
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(italianaLatin), { rel: 'stylesheet', href: fashionCss }],
  }),
  // The layout, its ornament and the status pages are one lazy chunk: a route's own static imports land in the entry
  // bundle every page of the site loads. A failed load or an unknown address stays inside the maison.
  component: lazyRouteComponent(() => import('@/components/rmhfashion/site/Layout')),
  errorComponent: lazyRouteComponent(() => import('@/components/rmhfashion/site/Layout'), 'FashionErrorRoute'),
  notFoundComponent: lazyRouteComponent(() => import('@/components/rmhfashion/site/Layout'), 'FashionNotFoundRoute'),
});
