import { createFileRoute } from '@tanstack/react-router';
import RmhCapitalLayout from '@/components/rmh-capital/Layout';
import { CapitalErrorPage, CapitalNotFoundPage } from '@/components/rmh-capital/StatusPage';
import rmhCapitalCss from '@/components/rmh-capital/rmh-capital.css?url';
import ventureFxCss from '@/components/venture-fx/venture-fx.css?url';
// Bodoni Moda (variable, optical-size axis) sets the whole microsite and Pinyon
// Script its flourishes; both are self-hosted (app/fonts/rmh-capital.css) with
// `font-display: optional`, and Bodoni's Latin file is preloaded. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-capital.css?url';
import bodoniLatin from '@/app/fonts/vendor/@fontsource-variable/bodoni-moda/files/bodoni-moda-latin-opsz-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The Palazzo is its own site: own palette (porphyry, marble and gilt), own type
// and ornament, own nav, footer, error and not-found pages. It ignores the main
// site's Day and Night editions and writes no `theme-color`. One stylesheet
// carries every page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/rmh-capital')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Capital' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(bodoniLatin),
      { rel: 'stylesheet', href: ventureFxCss },
      { rel: 'stylesheet', href: rmhCapitalCss },
    ],
  }),
  component: RmhCapitalLayout,
  // A failed load or an unknown address stays inside the microsite.
  errorComponent: ({ error, reset }) => (
    <RmhCapitalLayout>
      <CapitalErrorPage error={error} reset={reset} />
    </RmhCapitalLayout>
  ),
  notFoundComponent: () => (
    <RmhCapitalLayout>
      <CapitalNotFoundPage />
    </RmhCapitalLayout>
  ),
});
