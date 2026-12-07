import { createFileRoute } from '@tanstack/react-router';
import { VisitPage } from '@/components/rebar-rutabaga/VisitPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-visit.css?url';
import fontCss from '@/app/fonts/rebar-visit.css?url';
import face from '@/app/fonts/vendor/@fontsource/barlow-condensed/files/barlow-condensed-latin-700-normal.woff2?url';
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
      { rel: 'stylesheet', href: pageCss },
      { rel: 'stylesheet', href: fontCss },
      preloadFont(face),
    ],
  }),
  component: VisitPage,
});
