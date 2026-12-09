import { createFileRoute } from '@tanstack/react-router';
import AiLayout from '@/components/rmhtech/Layout';
import { AiErrorPage, AiNotFoundPage } from '@/components/rmhtech/StatusPage';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import rmhtechCss from '@/components/rmhtech/rmhtech.css?url';
// Fraunces (display), Literata (text) and DM Mono (figures), self-hosted with `font-display: optional`
// (app/fonts/fraunces.css). `optional` never swaps late, so every face a first page paints is preloaded: upright
// and italic Fraunces (the italic is the wordmark on every page), upright Literata and DM Mono 400 and 500 (the bar
// and buttons). See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/fraunces.css?url';
import frauncesLatin from '@/app/fonts/vendor/@fontsource-variable/fraunces/files/fraunces-latin-opsz-normal.woff2?url';
import frauncesItalicLatin from '@/app/fonts/vendor/@fontsource-variable/fraunces/files/fraunces-latin-opsz-italic.woff2?url';
import literataLatin from '@/app/fonts/vendor/@fontsource-variable/literata/files/literata-latin-wght-normal.woff2?url';
import dmMonoLatin from '@/app/fonts/vendor/@fontsource/dm-mono/files/dm-mono-latin-400-normal.woff2?url';
import dmMono500Latin from '@/app/fonts/vendor/@fontsource/dm-mono/files/dm-mono-latin-500-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The Adaptive Intelligence microsite: its own layout, nav, footer, error and
// not-found pages; the chart paper and the scope screen are fixed (it ignores the site's Day and Night editions).
// One stylesheet carries every page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/adaptive-intelligence')({
  head: () => ({
    // Every page sets its own title and card; this is what the error and not-found pages show.
    meta: [{ title: 'Adaptive Intelligence' }],
    links: [
      // Brand favicon — overrides the global RMH Studios favicon on every page of the microsite.
      { rel: 'icon', type: 'image/svg+xml', href: '/brand/adaptive-intelligence-favicon.svg' },
      { rel: 'icon', type: 'image/png', sizes: '32x32', href: '/brand/adaptive-intelligence-favicon-32.png' },
      { rel: 'icon', type: 'image/png', sizes: '16x16', href: '/brand/adaptive-intelligence-favicon-16.png' },
      { rel: 'apple-touch-icon', href: '/brand/adaptive-intelligence-apple-touch.png' },
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(frauncesLatin),
      preloadFont(frauncesItalicLatin),
      preloadFont(literataLatin),
      preloadFont(dmMonoLatin),
      preloadFont(dmMono500Latin),
      { rel: 'stylesheet', href: vfxCss },
      { rel: 'stylesheet', href: rmhtechCss },
    ],
  }),
  component: AiLayout,
  // A failed load or an unknown address stays inside the microsite.
  errorComponent: ({ error, reset }) => (
    <AiLayout>
      <AiErrorPage error={error} reset={reset} />
    </AiLayout>
  ),
  // An unknown address renders inside the layout's outlet, which already has the bar and footer.
  notFoundComponent: () => <AiNotFoundPage />,
});
