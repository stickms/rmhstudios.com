import { createFileRoute, notFound, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import WorkPage from '@/components/rmh-research/WorkPage';
import { ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import workCss from '@/components/rmh-research/pages/work.css?url';
import { paperLink, redirectToPaper } from '@/components/rmh-research/paper-link';
import { paperMeta } from '@/lib/rmh-research/meta.server';
import { researchCardPath } from '@/lib/rmh-research/og';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import { articleSchema, jsonLdScript } from '@/lib/schema';
import { buildMeta, buildCanonical } from '@/lib/seo';

// The title and abstract come from OpenAlex or another index on the server (lib/rmh-research/meta.server.ts).
const fetchPaperMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(({ data }) => paperMeta(data));

export const Route = createFileRoute('/rmh-research/paper/$paperId')({
  loader: async ({ params }) => {
    // An old address of the retired house archive (a kebab-case title) becomes a search for those words.
    if (!isWorkAddress(params.paperId)) {
      throw redirect({ to: '/rmh-research/search', search: { q: params.paperId.replace(/-/g, ' ').slice(0, 300) } });
    }
    // A DOI address lives on the splat route, whose segments keep their slashes.
    if (/^doi:/i.test(params.paperId)) {
      const link = paperLink(params.paperId);
      if (link) redirectToPaper(link);
    }
    const res = await fetchPaperMeta({ data: params.paperId });
    if (res && !res.found) throw notFound();
    if (res?.found && res.meta.id !== params.paperId) {
      const link = paperLink(res.meta.id);
      if (link) redirectToPaper(link);
    }
    return res?.found ? res.meta : null;
  },
  head: ({ params, loaderData, match }) => {
    const path = `/rmh-research/paper/${params.paperId}`;
    return {
      meta: buildMeta({
        title: loaderData ? `${loaderData.title} | RMH Research` : match.status === 'notFound' ? 'Paper not found | RMH Research' : 'Paper | RMH Research',
        description: loaderData?.description ?? 'A paper on RMH Research: its abstract, citations, references and PDF.',
        path,
        image: researchCardPath('paper', params.paperId),
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: workCss }],
      // lib/schema has no ScholarlyArticle builder; its Article builder fits a paper.
      scripts: loaderData
        ? [
            jsonLdScript(
              articleSchema({
                title: loaderData.title,
                description: loaderData.description,
                datePublished: String(loaderData.year ?? ''),
                path,
                section: loaderData.section,
              }),
            ),
          ]
        : [],
    };
  },
  component: WorkPage,
  // An address the indexes do not have: the not-found page is a sheet in the same room. Without
  // this the router hands the answer to the layout route, which replaces the layout and the room with it.
  notFoundComponent: ResearchNotFoundPage,
});
