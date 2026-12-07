import { createFileRoute } from '@tanstack/react-router';
import RmhResearchLayout from '@/components/rmh-research/Layout';
import { ResearchErrorPage, ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import rmhResearchCss from '@/components/rmh-research/rmh-research.css?url';
import fieldsCss from '@/components/rmh-research/pages/fields.css?url';
import authorsCss from '@/components/rmh-research/pages/authors.css?url';
import rIndexCss from '@/components/rmh-research/pages/r-index.css?url';
import psychologyCss from '@/components/rmh-research/pages/psychology.css?url';
import fxCss from '@/components/rmh-research/pages/fx.css?url';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import academyCss from '@/components/rmh-research/pages/academy.css?url';
// Playfair Display and Spectral are self-hosted (app/fonts/rmh-research.css); the upright
// Playfair Latin file, the face of every heading, is preloaded. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-research.css?url';
import playfairLatin from '@/app/fonts/vendor/@fontsource-variable/playfair-display/files/playfair-display-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Research is its own site: an academy whose every page is a different
// room, held together by a fixed ink bar, footer and menu, the wax seal and
// Spectral for text. It ignores the main site's Day and Night editions and
// writes no `theme-color`. Redesigned pages (index, archive, paper, authors)
// link their own sheet and display face from their route; the sheets of the
// pages still waiting for their turn are linked here until they move.
export const Route = createFileRoute('/rmh-research')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Research' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(playfairLatin),
      { rel: 'stylesheet', href: vfxCss },
      { rel: 'stylesheet', href: rmhResearchCss },
      { rel: 'stylesheet', href: fieldsCss },
      { rel: 'stylesheet', href: authorsCss },
      { rel: 'stylesheet', href: rIndexCss },
      { rel: 'stylesheet', href: psychologyCss },
      { rel: 'stylesheet', href: academyCss },
      { rel: 'stylesheet', href: fxCss },
    ],
  }),
  component: RmhResearchLayout,
  // A failed load or an unknown address stays inside the academy.
  errorComponent: ({ error, reset }) => (
    <RmhResearchLayout>
      <ResearchErrorPage error={error} reset={reset} />
    </RmhResearchLayout>
  ),
  notFoundComponent: () => (
    <RmhResearchLayout>
      <ResearchNotFoundPage />
    </RmhResearchLayout>
  ),
});
