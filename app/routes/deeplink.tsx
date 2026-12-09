import { Outlet, createFileRoute } from '@tanstack/react-router';
import DeeplinkLayout from '@/components/deeplink/Layout';
import { DeeplinkErrorPage, DeeplinkNotFoundPage } from '@/components/deeplink/StatusPage';
import deeplinkCss from '@/components/deeplink/deeplink.css?url';
// Deeplink Garamond (text and small capitals), IM Fell English (titles and the wordmark) and JetBrains Mono (figures) are
// self-hosted (app/fonts/deeplink.css); the Latin text and title files are preloaded. Every page's own display face and sheet are linked from its own route. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/deeplink.css?url';
import mathFontCss from '@/app/fonts/deeplink-math.css?url';
import garamondLatin from '@/app/fonts/vendor/upstream/deeplink-garamond/files/deeplink-garamond-latin-wght-normal.woff2?url';
import fellLatin from '@/app/fonts/vendor/@fontsource/im-fell-english/files/im-fell-english-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Deeplink is its own site: lapis, gilt and vellum on every page (`data-dl-page` and `data-dl-scheme`, written by the
// layout), whatever the site's Day and Night editions say. It writes no `theme-color`. The layout carries only the
// foundation sheet and the chrome; a page's sheet and faces come with the page.
export const Route = createFileRoute('/deeplink')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Deeplink' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      { rel: 'stylesheet', href: mathFontCss },
      preloadFont(garamondLatin),
      preloadFont(fellLatin),
      { rel: 'stylesheet', href: deeplinkCss },
      { rel: 'icon', type: 'image/svg+xml', href: '/brand/deeplink-favicon.svg' },
    ],
  }),
  component: () => (
    <DeeplinkLayout>
      <Outlet />
    </DeeplinkLayout>
  ),
  // A failed load or an unknown address stays inside the microsite.
  errorComponent: ({ error, reset }) => (
    <DeeplinkLayout status>
      <DeeplinkErrorPage error={error} reset={reset} />
    </DeeplinkLayout>
  ),
  notFoundComponent: () => (
    <DeeplinkLayout status>
      <DeeplinkNotFoundPage />
    </DeeplinkLayout>
  ),
});
