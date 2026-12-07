import { createFileRoute } from '@tanstack/react-router';
import RmhDatacenterLayout from '@/components/rmh-datacenter/Layout';
import { DcErrorPage, DcNotFoundPage } from '@/components/rmh-datacenter/StatusPage';
import datacenterCss from '@/components/rmh-datacenter/rmh-datacenter.css?url';
// The effects kit's mechanics (components/venture-fx/README.md); the cathedral skin is in the site's own sheet, after.
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
// Cormorant, Cormorant SC and IBM Plex Mono are self-hosted (app/fonts/rmh-datacenter.css); the Cormorant Latin file
// is preloaded because every first screen is set in it. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-datacenter.css?url';
import cormorantLatin from '@/app/fonts/vendor/@fontsource-variable/cormorant/files/cormorant-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Datacenter is its own site (the Cathedral of compute): its own bar, footer and pages, one dark scheme that
// ignores the main site's Day and Night editions, and no part of the main site's shell. One stylesheet carries every
// page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/rmh-datacenter')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Datacenter' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(cormorantLatin),
      { rel: 'stylesheet', href: vfxCss },
      { rel: 'stylesheet', href: datacenterCss },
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
