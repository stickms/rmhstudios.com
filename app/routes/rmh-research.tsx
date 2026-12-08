import { createFileRoute } from '@tanstack/react-router';
import RmhResearchLayout from '@/components/rmh-research/Layout';
import { ResearchErrorPage, ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import rmhResearchCss from '@/components/rmh-research/rmh-research.css?url';
// Playfair Display and Spectral are self-hosted (app/fonts/rmh-research.css); the upright
// Playfair Latin file, the face of every heading, is preloaded. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-research.css?url';
import playfairLatin from '@/app/fonts/vendor/@fontsource-variable/playfair-display/files/playfair-display-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Research is its own site: an academy whose every page is a different
// room, held together by a fixed ink bar, footer and menu, the wax seal and
// Spectral for text. It ignores the main site's Day and Night editions and
// writes no `theme-color`. Every page links its own sheet and display face
// from its route (or its section's route).
export const Route = createFileRoute('/rmh-research')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Research' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(playfairLatin),
      { rel: 'stylesheet', href: rmhResearchCss },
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
