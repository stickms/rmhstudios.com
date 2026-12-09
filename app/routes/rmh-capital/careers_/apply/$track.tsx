import { createFileRoute } from '@tanstack/react-router';
import ApplyPage from '@/components/rmh-capital/ApplyPage';
import { isApplyTrack } from '@/lib/rmh-capital/ids';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The file's `careers_` opts out of nesting under the Careers page, which renders no outlet: the application pages
// are siblings of it at /rmh-capital/careers/apply/$track. The head copy and the allow-list check live in a lazy
// chunk (lib/rmh-capital/meta.ts); an unknown track throws notFound(), which the layout renders inside the microsite.
export const Route = createFileRoute('/rmh-capital/careers_/apply/$track')({
  validateSearch: (search: Record<string, unknown>): { program?: string } => ({
    program: typeof search.program === 'string' ? search.program : undefined,
  }),
  loader: ({ params }) => import('@/lib/rmh-capital/meta').then((m) => m.capitalHead('apply', params.track)),
  head: ({ loaderData }) =>
    loaderData
      ? {
          meta: buildMeta({
            title: `${loaderData.title} — RMH Capital`,
            description: loaderData.description,
            path: loaderData.path,
            image: ogCardPath('section', 'rmh-capital'),
          }),
          links: [buildCanonical(loaderData.path)],
        }
      : {},
  component: ApplyRoute,
});

function ApplyRoute() {
  const { track } = Route.useParams();
  const { program } = Route.useSearch();
  return isApplyTrack(track) ? <ApplyPage key={track} track={track} initialProgram={program} /> : null;
}
