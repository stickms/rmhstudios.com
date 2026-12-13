import { createFileRoute } from '@tanstack/react-router';
import RmhResearchLayout from '@/components/rmh-research/Layout';
import { ResearchErrorPage, ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import rmhResearchCss from '@/components/rmh-research/rmh-research.css?url';
// Fraunces, Public Sans and JetBrains Mono are self-hosted (app/fonts/rmh-research.css). The upright Fraunces and
// Public Sans Latin files, the display face and the text face, are preloaded. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-research.css?url';
import frauncesLatin from '@/app/fonts/vendor/@fontsource-variable/fraunces/files/fraunces-latin-opsz-normal.woff2?url';
import publicSansLatin from '@/app/fonts/vendor/@fontsource-variable/public-sans/files/public-sans-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Research is its own site: a research co-scientist on a pale bench, with its own bar, footer, controls and
// faces (components/rmh-research). It follows the main site's Day and Night editions. Every page links its own
// sheet from its route.
export const Route = createFileRoute('/rmh-research')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Research' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(frauncesLatin),
      preloadFont(publicSansLatin),
      { rel: 'stylesheet', href: rmhResearchCss },
    ],
  }),
  component: RmhResearchLayout,
  // A failed load or an unknown address stays inside the microsite.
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
