import { createFileRoute } from '@tanstack/react-router';
import PsychologyPage from '@/components/rmh-research/PsychologyPage';
import { buildMeta, buildCanonical } from '@/lib/seo';
import legacyCss from '@/components/rmh-research/legacy.css?url';
// The folio sheet keeps its own faces, Fraunces and JetBrains Mono (app/fonts/rmh-research-legacy.css), now that the
// microsite sets everything else in Literata; the upright Fraunces Latin file is preloaded on these three routes only.
import legacyFontsCss from '@/app/fonts/rmh-research-legacy.css?url';
import frauncesLatin from '@/app/fonts/vendor/@fontsource-variable/fraunces/files/fraunces-latin-opsz-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import psychologyCss from '@/components/rmh-research/pages/psychology.css?url';

const PATH = '/rmh-research/psychology';

// The research behind how the site behaves. This was the standalone /psychology
// page; it is the Psychology & Behaviour section of RMH Research now, and
// /psychology redirects here.
export const Route = createFileRoute('/rmh-research/psychology')({
  head: () => ({
    meta: buildMeta({
      title: 'Psychology | RMH Research',
      description:
        'The psychology research behind how RMH Studios works, the people who did it, and the things we choose not to do.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: legacyFontsCss },
      preloadFont(frauncesLatin),
      { rel: 'stylesheet', href: legacyCss },
      { rel: 'stylesheet', href: psychologyCss },
    ],
  }),
  component: PsychologyPage,
});
