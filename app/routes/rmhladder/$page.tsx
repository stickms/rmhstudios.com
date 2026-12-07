import { createFileRoute, notFound } from '@tanstack/react-router';
import { FrontPageView } from '@/components/rmhladder/front/FrontPageView';
import { isFrontPage } from '@/lib/rmhladder/front-pages';
import { breadcrumbSchema, jsonLdScript } from '@/lib/schema';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
// Each front page has its own sheet and display face, linked by its slug here and nowhere else.
import howCss from '@/components/rmhladder/front/how.css?url';
import rungsCss from '@/components/rmhladder/front/rungs.css?url';
import faqCss from '@/components/rmhladder/front/faq.css?url';
import howFonts from '@/app/fonts/rmhladder-how.css?url';
import rungsFonts from '@/app/fonts/rmhladder-rungs.css?url';
import faqFonts from '@/app/fonts/rmhladder-faq.css?url';
import bonaLatin from '@/app/fonts/vendor/@fontsource/bona-nova/files/bona-nova-latin-400-normal.woff2?url';
import smoochLatin from '@/app/fonts/vendor/@fontsource-variable/smooch-sans/files/smooch-sans-latin-wght-normal.woff2?url';
import baskervilleLatin from '@/app/fonts/vendor/@fontsource-variable/libre-baskerville/files/libre-baskerville-latin-wght-normal.woff2?url';

// The public front pages: how it works, the rungs and the questions, one route over the FRONT_PAGES table
// (lib/rmhladder/front-pages.ts). Static siblings (jobs, pipeline, …) always match first. The head keeps its
// English here, not in the page components: what a route touches outside its component lands in the entry bundle.
const HEADS = {
  'how-it-works': {
    title: 'How it works | RMH Ladder',
    name: 'How it works',
    description:
      'Seven steps from a company hiring system to your list: the boards read, the early-career classifier, 100 points of verification evidence, relevance, rechecks and alerts.',
    links: [
      { rel: 'stylesheet', href: howFonts },
      preloadFont(bonaLatin),
      { rel: 'stylesheet', href: howCss },
    ],
  },
  rungs: {
    title: 'The rungs | RMH Ladder',
    name: 'The rungs',
    description:
      'The seven rungs of an RMH Ladder pipeline, from not applied to offer: what each asks of you and the tool the desk gives you there.',
    links: [
      { rel: 'stylesheet', href: rungsFonts },
      preloadFont(smoochLatin),
      { rel: 'stylesheet', href: rungsCss },
    ],
  },
  faq: {
    title: 'Questions | RMH Ladder',
    name: 'Questions',
    description:
      'Where RMH Ladder jobs come from, what verified means, what happens to your resume, and what the ladder will never do.',
    links: [
      { rel: 'stylesheet', href: faqFonts },
      preloadFont(baskervilleLatin),
      { rel: 'stylesheet', href: faqCss },
    ],
  },
} as const;

export const Route = createFileRoute('/rmhladder/$page')({
  beforeLoad: ({ params }) => {
    if (!isFrontPage(params.page)) throw notFound();
  },
  head: ({ params }) => {
    if (!isFrontPage(params.page)) return {};
    const head = HEADS[params.page];
    const path = `/rmhladder/${params.page}`;
    return {
      meta: buildMeta({
        title: head.title,
        description: head.description,
        path,
        image: ogCardPath('section', 'rmhladder'),
      }),
      links: [buildCanonical(path), ...head.links],
      scripts: [
        jsonLdScript(
          breadcrumbSchema([
            { name: 'RMH Ladder', path: '/rmhladder' },
            { name: head.name, path },
          ]),
        ),
      ],
    };
  },
  component: FrontRoute,
});

function FrontRoute() {
  const { page } = Route.useParams();
  return isFrontPage(page) ? <FrontPageView key={page} page={page} /> : null;
}
