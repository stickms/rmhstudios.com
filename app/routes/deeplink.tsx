import { Outlet, createFileRoute } from '@tanstack/react-router';
import DeeplinkLayout from '@/components/deeplink/Layout';
import { DeeplinkErrorPage, DeeplinkNotFoundPage } from '@/components/deeplink/StatusPage';
import deeplinkCss from '@/components/deeplink/deeplink.css?url';
// Geist (every word) and Geist Mono (eyebrows, figures, readouts and the rail) are self-hosted (app/fonts/deeplink-clinic.css)
// with `font-display: swap` over metric-matched local fallbacks; both Latin files are preloaded. STIX Two Math is the third
// face, for MathML only. Every page's own sheet is linked from its own route. See lib/fonts/self-hosted.ts.
import clinicFontsCss from '@/app/fonts/deeplink-clinic.css?url';
import mathFontCss from '@/app/fonts/deeplink-math.css?url';
import geistLatin from '@/app/fonts/vendor/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2?url';
import geistMonoLatin from '@/app/fonts/vendor/@fontsource-variable/geist-mono/files/geist-mono-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Deeplink is its own site: the bright clinic on every page (cool white, graphite and one teal accent; `data-dl-page`
// and `data-dl-scheme`, written by the layout), whatever the site's Day and Night editions say. It writes no `theme-color`.
// The layout carries the foundation sheet and the chrome; a page's own sheet comes with the page.
export const Route = createFileRoute('/deeplink')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Deeplink' }],
    links: [
      { rel: 'stylesheet', href: clinicFontsCss },
      { rel: 'stylesheet', href: mathFontCss },
      preloadFont(geistLatin),
      preloadFont(geistMonoLatin),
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
