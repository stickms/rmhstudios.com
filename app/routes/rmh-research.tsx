import { createFileRoute } from '@tanstack/react-router';
import RmhResearchLayout from '@/components/rmh-research/Layout';
import { ResearchErrorPage, ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import rmhResearchCss from '@/components/rmh-research/rmh-research.css?url';
import roomCss from '@/components/rmh-research/room.css?url';
import siloCss from '@/components/rmh-research/silo/silo.css?url';
import { roomGate } from '@/components/rmh-research/silo/room-gate';
import notationCss from '@/components/rmh-research/notation.css?url';
import composerCss from '@/components/rmh-research/composer.css?url';
import extensionCss from '@/components/rmh-research/extension.css?url';
import effectsCss from '@/components/rmh-research/effects.css?url';
import paperCss from '@/components/rmh-research/paper/paper.css?url';
// Literata, Formula (the two KaTeX faces) and Noto Naskh Arabic are self-hosted (app/fonts/rmh-research.css), all
// `swap` behind a metric-matched 'Literata Fallback'. Only the upright Literata Latin file is preloaded: it sets every
// word of the first screen. Formula, italic, Latin Extended and Naskh load by `unicode-range` when a page uses them.
// See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-research.css?url';
import literataLatin from '@/app/fonts/vendor/@fontsource-variable/literata/files/literata-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Research is its own site, drawn in Concept-script: Frege's notation for a judgement (the bar, the content
// stroke, branches and ticks) as its controls, lists and figures, with its own faces (components/rmh-research). It is
// one room: home is the room, and every other page is a sheet of paper held in it, with its own head and foot and no
// bar or footer. It follows the main site's Day and Night editions. The foundation sheet holds the tokens and the
// shared vocabulary; room.css holds the room's ground and the sheet; notation.css holds the strokes; every page links
// its own sheet from its route.
export const Route = createFileRoute('/rmh-research')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Research' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(literataLatin),
      { rel: 'stylesheet', href: rmhResearchCss },
      { rel: 'stylesheet', href: roomCss },
      // The room is behind every page, so its sheet is here and not on the home route.
      { rel: 'stylesheet', href: siloCss },
      { rel: 'stylesheet', href: notationCss },
      { rel: 'stylesheet', href: composerCss },
      { rel: 'stylesheet', href: extensionCss },
      { rel: 'stylesheet', href: effectsCss },
      // The paper's tokens and pieces, last: it wins over the older sheets above until they are retired.
      { rel: 'stylesheet', href: paperCss },
    ],
  }),
  // A page's content stays on its sheet until the sheet has turned away from the reader: the room holds the next
  // page's load for that third of a second (silo/room-gate.ts). Nothing waits on the server or for a preload.
  beforeLoad: ({ preload }) => (preload ? undefined : roomGate()),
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
