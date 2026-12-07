import { createFileRoute } from '@tanstack/react-router';
import RmhDatacenterLayout from '@/components/rmh-datacenter/Layout';
import { DcErrorPage, DcNotFoundPage } from '@/components/rmh-datacenter/StatusPage';
import themeCss from '@/components/rmh-datacenter/theme.css?url';
// IBM Plex Mono 400 and 600 are self-hosted (app/fonts/dc-chrome.css); the 600 Latin file is preloaded because the
// bar's wordmark is set in it on every page. See lib/fonts/self-hosted.ts.
import chromeFonts from '@/app/fonts/dc-chrome.css?url';
import plexMonoLatin600 from '@/app/fonts/vendor/@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-600-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Datacenter is its own site: its own bar, patch-panel menu and footer, one neutral chrome ground, and no part of
// the main site's shell. The layout carries only the chrome. Every page links its own sheet, palette and faces from its
// own route (pages/<page>.css, app/fonts/dc-<page>.css), so a visit to one page never pays for another page's.
export const Route = createFileRoute('/rmh-datacenter')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Datacenter' }],
    links: [{ rel: 'stylesheet', href: chromeFonts }, preloadFont(plexMonoLatin600), { rel: 'stylesheet', href: themeCss }],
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
