import { createFileRoute } from '@tanstack/react-router';
import RmhResearchLayout from '@/components/rmh-research/Layout';
import { ResearchErrorPage, ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import rmhResearchCss from '@/components/rmh-research/rmh-research.css?url';
import notationCss from '@/components/rmh-research/notation.css?url';
import composerCss from '@/components/rmh-research/composer.css?url';
import extensionCss from '@/components/rmh-research/extension.css?url';
import effectsCss from '@/components/rmh-research/effects.css?url';
// Literata, Formula (the two KaTeX faces) and Noto Naskh Arabic are self-hosted (app/fonts/rmh-research.css), all
// `swap` behind a metric-matched 'Literata Fallback'. Only the upright Literata Latin file is preloaded: it sets every
// word of the first screen. Formula, italic, Latin Extended and Naskh load by `unicode-range` when a page uses them.
// See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-research.css?url';
import literataLatin from '@/app/fonts/vendor/@fontsource-variable/literata/files/literata-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Research is its own site, drawn in Concept-script: Frege's notation for a judgement (the bar, the content
// stroke, branches and ticks) as its controls, lists and figures, with its own running head, colophon and faces
// (components/rmh-research). It follows the main site's Day and Night editions. The foundation sheet holds the
// tokens and the shared vocabulary; notation.css holds the strokes; every page links its own sheet from its route.
export const Route = createFileRoute('/rmh-research')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Research' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(literataLatin),
      { rel: 'stylesheet', href: rmhResearchCss },
      { rel: 'stylesheet', href: notationCss },
      { rel: 'stylesheet', href: composerCss },
      { rel: 'stylesheet', href: extensionCss },
      { rel: 'stylesheet', href: effectsCss },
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
