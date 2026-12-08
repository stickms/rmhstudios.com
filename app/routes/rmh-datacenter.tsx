import { createFileRoute } from '@tanstack/react-router';
import RmhDatacenterLayout from '@/components/rmh-datacenter/Layout';
import { DcErrorPage, DcNotFoundPage } from '@/components/rmh-datacenter/StatusPage';
import themeCss from '@/components/rmh-datacenter/theme.css?url';
// The site's three faces are self-hosted and linked here, so every page has them and none links its own: IBM Plex Mono
// (app/fonts/dc-chrome.css, the bar and every readout), Anybody (dc-display.css, the one display face, each page choosing
// its width) and Atkinson Hyperlegible (dc-text.css, body and controls). The first-screen file of each is preloaded.
// See lib/fonts/self-hosted.ts.
import chromeFonts from '@/app/fonts/dc-chrome.css?url';
import displayFonts from '@/app/fonts/dc-display.css?url';
import textFonts from '@/app/fonts/dc-text.css?url';
import plexMonoLatin600 from '@/app/fonts/vendor/@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-600-normal.woff2?url';
import anybodyLatin from '@/app/fonts/vendor/@fontsource-variable/anybody/files/anybody-latin-wdth-normal.woff2?url';
import atkinsonLatin400 from '@/app/fonts/vendor/@fontsource/atkinson-hyperlegible/files/atkinson-hyperlegible-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Datacenter is its own site: its own bar, patch-panel menu and footer, graphite on every page, and no part of the
// main site's shell. The layout carries the chrome, the site tokens and the three faces. Every page links its own
// layout sheet (pages/<page>.css) from its own route, so a visit to one page never pays for another page's.
export const Route = createFileRoute('/rmh-datacenter')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Datacenter' }],
    links: [
      { rel: 'stylesheet', href: chromeFonts },
      { rel: 'stylesheet', href: displayFonts },
      { rel: 'stylesheet', href: textFonts },
      preloadFont(plexMonoLatin600),
      preloadFont(anybodyLatin),
      preloadFont(atkinsonLatin400),
      { rel: 'stylesheet', href: themeCss },
    ],
  }),
  component: RmhDatacenterLayout,
  // A failed load or an unknown address stays inside the microsite.
  errorComponent: ({ error, reset }) => (
    <RmhDatacenterLayout>
      <DcErrorPage error={error} reset={reset} />
    </RmhDatacenterLayout>
  ),
  notFoundComponent: () => (
    <RmhDatacenterLayout>
      <DcNotFoundPage />
    </RmhDatacenterLayout>
  ),
});
