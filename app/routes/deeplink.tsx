import { createFileRoute, Outlet } from '@tanstack/react-router';
import DeeplinkLayout from '@/components/deeplink/Layout';
import { DeeplinkErrorPage, DeeplinkNotFoundPage } from '@/components/deeplink/StatusPage';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import deeplinkCss from '@/components/deeplink/deeplink.css?url';
// IM Fell English, EB Garamond and JetBrains Mono are self-hosted (app/fonts/deeplink.css); the Latin display and
// text files are preloaded. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/deeplink.css?url';
import fellLatin from '@/app/fonts/vendor/@fontsource/im-fell-english/files/im-fell-english-latin-400-normal.woff2?url';
import garamondLatin from '@/app/fonts/vendor/@fontsource-variable/eb-garamond/files/eb-garamond-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Deeplink is its own site: lapis night, gilt and vellum, whatever the site's Day and Night editions say. It
// writes no `theme-color`. One stylesheet carries every page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/deeplink')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Deeplink' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(fellLatin),
      preloadFont(garamondLatin),
      { rel: 'stylesheet', href: vfxCss },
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
    <DeeplinkLayout>
      <DeeplinkErrorPage error={error} reset={reset} />
    </DeeplinkLayout>
  ),
  notFoundComponent: () => (
    <DeeplinkLayout>
      <DeeplinkNotFoundPage />
    </DeeplinkLayout>
  ),
});
