import { createFileRoute } from '@tanstack/react-router';
import PsychologyPage from '@/components/rmh-research/PsychologyPage';
import { buildMeta, buildCanonical } from '@/lib/seo';
import psychologyCss from '@/components/rmh-research/pages/psychology.css?url';
// Gloock sets the title and the card headings; loaded by this route only (see lib/fonts/self-hosted.ts).
import gloockCss from '@/app/fonts/rmh-research-psychology.css?url';
import gloockLatin from '@/app/fonts/vendor/@fontsource/gloock/files/gloock-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rmh-research/psychology';

// The research behind how the site behaves. This was the standalone /psychology
// page; it is the Psychology & Behaviour section of RMH Research now, and
// /psychology redirects here.
export const Route = createFileRoute('/rmh-research/psychology')({
  head: () => ({
    meta: buildMeta({
      title: 'Psychology — RMH Research',
      description:
        'The psychology research behind how RMH Studios works, the people who did it, and the things we choose not to do.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: gloockCss }, preloadFont(gloockLatin), { rel: 'stylesheet', href: psychologyCss }],
  }),
  component: PsychologyPage,
});
