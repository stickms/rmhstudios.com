import { createFileRoute } from '@tanstack/react-router';
import RmhPmcLayout from '@/components/rmh-pmc/Layout';
import { PmcErrorPage, PmcNotFoundPage } from '@/components/rmh-pmc/StatusPage';
import rmhPmcCss from '@/components/rmh-pmc/rmh-pmc.css?url';
// Archivo is self-hosted (app/fonts/rmh-pmc.css); its Latin file is preloaded. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-pmc.css?url';
import archivoLatin from '@/app/fonts/vendor/@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// Archivo (variable, width axis) sets the whole microsite, which is dark only
// and ignores the site's Day and Night editions. It writes no `theme-color`.
// One stylesheet carries every page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/rmh-pmc')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH PMC' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(archivoLatin), { rel: 'stylesheet', href: rmhPmcCss }],
  }),
  component: RmhPmcLayout,
  // A failed load or an unknown address stays inside the microsite.
  errorComponent: ({ error, reset }) => (
    <RmhPmcLayout>
      <PmcErrorPage error={error} reset={reset} />
    </RmhPmcLayout>
  ),
  notFoundComponent: () => (
    <RmhPmcLayout>
      <PmcNotFoundPage />
    </RmhPmcLayout>
  ),
});
