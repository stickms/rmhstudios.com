import { createFileRoute } from '@tanstack/react-router';
import { VisitPage } from '@/components/rebar-rutabaga/VisitPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-visit.css?url';
// The page's own clashing faces (Rubik Mono One, Lobster, Limelight). The sheet is `font-display: optional`, so the
// three faces on the first screen are preloaded: the address and the numerals (Rubik Mono One), the title ribbon and
// the balloons (Lobster), and the enamel sign and the tags (Limelight). Reading text stays Alegreya, from the shell.
import faceSheet from '@/app/fonts/rr-visit.css?url';
import rubikFace from '@/app/fonts/vendor/@fontsource/rubik-mono-one/files/rubik-mono-one-latin-400-normal.woff2?url';
import lobsterFace from '@/app/fonts/vendor/@fontsource/lobster/files/lobster-latin-400-normal.woff2?url';
import limelightFace from '@/app/fonts/vendor/@fontsource/limelight/files/limelight-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/visit';

export const Route = createFileRoute('/rebar-rutabaga/visit')({
  head: () => ({
    meta: buildMeta({
      title: 'Visit — Rebar & Rutabaga',
      description:
        'Verkstadsgatan 4, Göteborg. How to find the foundry, when the doors open, what to wear, and what the room asks of you.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(rubikFace),
      preloadFont(lobsterFace),
      preloadFont(limelightFace),
    ],
  }),
  component: VisitPage,
});
