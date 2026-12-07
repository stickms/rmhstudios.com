import { createFileRoute } from '@tanstack/react-router';
import HomesLayout from '@/components/homes/chrome/Layout';
import { HomesErrorPage, HomesNotFoundPage } from '@/components/homes/chrome/StatusPage';
import homesCss from '@/components/homes/homes.css?url';
// Familjen Grotesk (the wordmark, the menu's names and the 404) is self-hosted (app/fonts/homes.css) and its Latin file
// is preloaded. Every page links its own display face from its own route. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/homes.css?url';
import familjenLatin from '@/app/fonts/vendor/@fontsource-variable/familjen-grotesk/files/familjen-grotesk-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMHHomes is its own site: a graphite bar and a brass porch light around six pages that are each a different kind of
// object (a plat map, a roll of film, a spec sheet, a yard sign, a key cabinet, a computation pad), each drawing its own
// ground. It ignores the main site's Day and Night editions. Each page's route links its own sheet and face.
export const Route = createFileRoute('/homes')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMHHomes' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(familjenLatin), { rel: 'stylesheet', href: homesCss }],
  }),
  component: HomesLayout,
  // A failed load or an unknown address stays inside the site.
  errorComponent: ({ error, reset }) => (
    <HomesLayout>
      <HomesErrorPage error={error} reset={reset} />
    </HomesLayout>
  ),
  notFoundComponent: () => (
    <HomesLayout>
      <HomesNotFoundPage />
    </HomesLayout>
  ),
});
