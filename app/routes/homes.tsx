import { createFileRoute } from '@tanstack/react-router';
import HomesLayout from '@/components/homes/chrome/Layout';
import { HomesErrorPage, HomesNotFoundPage } from '@/components/homes/chrome/StatusPage';
import homesCss from '@/components/homes/homes.css?url';
// Familjen Grotesk (all text) and Sofia Sans Extra Condensed (every figure) are self-hosted (app/fonts/homes.css) and
// their Latin files are preloaded. No page links a face of its own. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/homes.css?url';
import familjenLatin from '@/app/fonts/vendor/@fontsource-variable/familjen-grotesk/files/familjen-grotesk-latin-wght-normal.woff2?url';
import sofiaLatin from '@/app/fonts/vendor/@fontsource-variable/sofia-sans-extra-condensed/files/sofia-sans-extra-condensed-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMHHomes is its own site: a fire-insurance atlas. Six sheets (a plat map, a roll of film, a spec sheet, a yard sign, a
// key board, a computation pad) on one atlas-manila ground under a light bar. It ignores the main site's Day and Night
// editions. Each page's route links its own sheet.
export const Route = createFileRoute('/homes')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMHHomes' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(familjenLatin), preloadFont(sofiaLatin), { rel: 'stylesheet', href: homesCss }],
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
