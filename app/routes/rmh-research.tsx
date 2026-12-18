import { createFileRoute } from '@tanstack/react-router';
import RmhResearchLayout from '@/components/rmh-research/Layout';
import { ResearchErrorPage, ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import roomCss from '@/components/rmh-research/room.css?url';
import siloCss from '@/components/rmh-research/silo/silo.css?url';
import { roomGate } from '@/components/rmh-research/silo/room-gate';
import paperCss from '@/components/rmh-research/paper/paper.css?url';
// Literata, IBM Plex Mono and Noto Naskh Arabic are self-hosted (app/fonts/rmh-research.css), all `swap` behind
// metric-matched fallbacks. Only the upright Literata Latin file is preloaded: it sets every word of the first screen.
// The rest load by `unicode-range` when a page uses them.
// See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-research.css?url';
import literataLatin from '@/app/fonts/vendor/@fontsource-variable/literata/files/literata-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Research is its own site: one room, where home is the room and every other page is a sheet of paper held in
// it, with its own head and foot and no bar or footer. It follows the main site's Day and Night editions. room.css
// holds the room's ground and the sheet, silo.css the room's own canvas and the home document, paper.css the
// paper's tokens and pieces; every page links its own small sheet from its route.
export const Route = createFileRoute('/rmh-research')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Research' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(literataLatin),
      { rel: 'stylesheet', href: roomCss },
      // The room is behind every page, so its sheet is here and not on the home route.
      { rel: 'stylesheet', href: siloCss },
      // The paper's tokens and pieces.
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
