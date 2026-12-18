import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import WorkPage from '@/components/rmh-research/WorkPage';
import { ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import workCss from '@/components/rmh-research/pages/work.css?url';
import { doiAddressFromSplat, paperLink, paperPath, redirectToPaper } from '@/components/rmh-research/paper-link';
import { paperMeta } from '@/lib/rmh-research/meta.server';
import { researchCardPath } from '@/lib/rmh-research/og';
import { articleSchema, jsonLdScript } from '@/lib/schema';
import { buildMeta, buildCanonical } from '@/lib/seo';

// The title and abstract come from OpenAlex or another index on the server (lib/rmh-research/meta.server.ts).
const fetchPaperMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(({ data }) => paperMeta(data));

/** The page path of a DOI address: `/rmh-research/paper/doi/10.1038/nature14539`, its slashes kept. */
function pathOf(address: string): string {
  const link = paperLink(address);
  return link ? paperPath(link) : '/rmh-research/paper/doi';
}

// A paper addressed by its DOI, at `/rmh-research/paper/doi/<the DOI>`. A DOI holds slashes, and a slash encoded into
// one path segment (`%2F`) is answered 404 by Apache before the app sees it, so the DOI's own segments make the path.
// When OpenAlex knows the paper, the page redirects to its OpenAlex address; otherwise the record comes from Crossref
// or DataCite and lives here.
export const Route = createFileRoute('/rmh-research/paper/doi/$')({
  loader: async ({ params }) => {
    const address = doiAddressFromSplat(params._splat);
    if (address === 'doi:') throw notFound();
    const res = await fetchPaperMeta({ data: address });
    if (res && !res.found) throw notFound();
    if (res?.found) {
      // The paper's own address: its OpenAlex id, or this DOI in lower case. Anything else redirects there once.
      const link = paperLink(res.meta.id);
      const here = link?.kind === 'route' && link.to === '/rmh-research/paper/doi/$' && link.params._splat === params._splat;
      if (link && !here) redirectToPaper(link);
    }
    return res?.found ? res.meta : null;
  },
  head: ({ params, loaderData }) => {
    const address = doiAddressFromSplat(params._splat);
    const path = pathOf(address);
    return {
      meta: buildMeta({
        title: loaderData ? `${loaderData.title} | RMH Research` : 'Paper | RMH Research',
        description: loaderData?.description ?? 'A paper on RMH Research: its abstract, citations, references and PDF.',
        path,
        // A DOI holds `/`, so the card's id travels in the query (researchCardPath), never in the path.
        image: researchCardPath('paper', address),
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
