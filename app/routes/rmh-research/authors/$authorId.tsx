import { createFileRoute, notFound, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import ResearcherPage from '@/components/rmh-research/ResearcherPage';
import { ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import researcherCss from '@/components/rmh-research/pages/researcher.css?url';
import { authorMeta } from '@/lib/rmh-research/meta.server';
import { researchCardPath } from '@/lib/rmh-research/og';
import { isAuthorAddress } from '@/lib/rmh-research/scholar/ids';
import { buildMeta, buildCanonical } from '@/lib/seo';

// The name comes from OpenAlex on the server (lib/rmh-research/meta.server.ts), so no source client is in the entry.
const fetchAuthorMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(({ data }) => authorMeta(data));

export const Route = createFileRoute('/rmh-research/authors/$authorId')({
  loader: async ({ params }) => {
    // An old address of the retired house archive (a kebab-case name) becomes a search for that name.
    if (!isAuthorAddress(params.authorId)) {
      throw redirect({ to: '/rmh-research/search', search: { q: params.authorId.replace(/-/g, ' ').slice(0, 80), kind: 'authors' } });
    }
    const res = await fetchAuthorMeta({ data: params.authorId });
    if (res && !res.found) throw notFound();
    if (res?.found && res.meta.id !== params.authorId) {
      throw redirect({ to: '/rmh-research/authors/$authorId', params: { authorId: res.meta.id } });
    }
    return res?.found ? res.meta : null;
  },
  head: ({ params, loaderData, match }) => {
    const path = `/rmh-research/authors/${params.authorId}`;
    return {
      meta: buildMeta({
        title: loaderData ? `${loaderData.title} | RMH Research` : match.status === 'notFound' ? 'Researcher not found | RMH Research' : 'Researcher | RMH Research',
        description: loaderData?.description ?? 'A researcher on RMH Research: their papers, citations and r-index.',
        path,
        image: researchCardPath('author', params.authorId),
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: researcherCss }],
    };
  },
  component: ResearcherPage,
  // An address the indexes do not have: the not-found page is a sheet in the same room. Without
  // this the router hands the answer to the layout route, which replaces the layout and the room with it.
  notFoundComponent: ResearchNotFoundPage,
});
