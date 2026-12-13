import { createFileRoute, redirect } from '@tanstack/react-router';
import ReaderPage from '@/components/rmh-research/reader/ReaderPage';
import readerCss from '@/components/rmh-research/pages/reader.css?url';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import { workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

// The reader repeats the paper's page with its PDF; the paper's page is the one search engines should keep, so this
// one is noindex and names it as canonical.
export const Route = createFileRoute('/rmh-research/read/$paperId')({
  beforeLoad: ({ params }) => {
    if (!isWorkAddress(params.paperId)) throw redirect({ to: '/rmh-research/read' });
  },
  loader: ({ context, params }) => prefetchRouteQuery(context.queryClient, workQueryOptions(params.paperId)),
  head: ({ params }) => {
    const paper = `/rmh-research/paper/${params.paperId}`;
    return {
      meta: [
        ...buildMeta({
          title: 'Reading | RMH Research',
          description: 'Read an openly licensed paper on RMH Research: find in the text, the contents, citations and your own notes.',
          path: `/rmh-research/read/${params.paperId}`,
        }),
        { name: 'robots', content: 'noindex, follow' },
      ],
      links: [buildCanonical(paper), { rel: 'stylesheet', href: readerCss }],
    };
  },
  component: ReaderPage,
});
