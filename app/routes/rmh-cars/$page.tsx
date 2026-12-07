import { createFileRoute, notFound } from '@tanstack/react-router';
import { EditorialPage } from '@/components/rmh-cars/EditorialPage';
import { PAGE_HEAD, isPageSlug } from '@/lib/rmh-cars/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The Mews' editorial pages (rideshare, fares, safety, ownership, heritage) share one route record: every record costs
// bytes in the entry bundle all pages load. The static siblings (models, ride, drive) are matched before this one.
export const Route = createFileRoute('/rmh-cars/$page')({
  beforeLoad: ({ params }) => {
    if (!isPageSlug(params.page)) throw notFound();
  },
  head: ({ params }) => {
    if (!isPageSlug(params.page)) return {};
    const path = `/rmh-cars/${params.page}`;
    const [title, description] = PAGE_HEAD[params.page];
    return { meta: buildMeta({ title: `${title} | RMH Cars`, description, path, image: ogCardPath('section', 'cars') }), links: [buildCanonical(path)] };
  },
  component: Editorial,
});

function Editorial() {
  const { page } = Route.useParams();
  return isPageSlug(page) ? <EditorialPage key={page} slug={page} /> : null;
}
