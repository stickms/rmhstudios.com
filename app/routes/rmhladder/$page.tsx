import { createFileRoute, notFound } from '@tanstack/react-router';
import { FrontPageView } from '@/components/rmhladder/front/FrontPageView';
import { isFrontPage } from '@/lib/rmhladder/front-pages';
import { breadcrumbSchema, jsonLdScript } from '@/lib/schema';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import serifLatin from '@/app/fonts/vendor/@fontsource-variable/source-serif-4/files/source-serif-4-latin-wght-normal.woff2?url';
// Each front page has its own sheet, linked by its slug here and nowhere else; the faces are the site's (rmhladder.tsx).
import howCss from '@/components/rmhladder/front/how.css?url';
import rungsCss from '@/components/rmhladder/front/rungs.css?url';
import faqCss from '@/components/rmhladder/front/faq.css?url';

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
      preloadFont(serifLatin),
      { rel: 'stylesheet', href: howCss },
    ],
  },
  rungs: {
    title: 'The rungs | RMH Ladder',
    name: 'The rungs',
    description:
      'The seven rungs of an RMH Ladder pipeline, from not applied to offer: what each asks of you and the tool the desk gives you there.',
    links: [
      { rel: 'stylesheet', href: rungsCss },
    ],
  },
  faq: {
    title: 'Questions | RMH Ladder',
    name: 'Questions',
    description:
      'Where RMH Ladder jobs come from, what verified means, what happens to your resume, and what the ladder will never do.',
    links: [
      preloadFont(serifLatin),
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
