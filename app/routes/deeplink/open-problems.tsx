import { createFileRoute } from '@tanstack/react-router';
import fontsCss from '@/app/fonts/deeplink-open.css?url';
import leagueGothicLatin from '@/app/fonts/vendor/@fontsource-variable/league-gothic/files/league-gothic-latin-wdth-normal.woff2?url';
import { OpenProblemsPage } from '@/components/deeplink/pages/OpenProblemsPage';
import openCss from '@/components/deeplink/styles/open.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/open-problems';

// A deck of ochre sheets in League Gothic, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/open-problems')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS['open-problems'].title),
      description: PAGE_HEADS['open-problems'].description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(leagueGothicLatin), { rel: 'stylesheet', href: refsCss }, { rel: 'stylesheet', href: openCss }],
  }),
  component: OpenProblemsPage,
});
