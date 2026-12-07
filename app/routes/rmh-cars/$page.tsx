import { createFileRoute, notFound } from '@tanstack/react-router';
import { EditorialPage } from '@/components/rmh-cars/EditorialPage';
import faresCss from '@/components/rmh-cars/pages/fares.css?url';
// The tariff's receipt face (Cutive Mono) and its stylesheet belong to the fares record alone.
import faresFonts from '@/app/fonts/rmh-cars-fares.css?url';
import cutiveLatin from '@/app/fonts/vendor/@fontsource/cutive-mono/files/cutive-mono-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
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
    const own =
      params.page === 'fares'
        ? [{ rel: 'stylesheet', href: faresFonts }, preloadFont(cutiveLatin), { rel: 'stylesheet', href: faresCss }]
        : [];
    return {
      meta: buildMeta({ title: `${title} | RMH Cars`, description, path, image: ogCardPath('section', 'cars') }),
      links: [buildCanonical(path), ...own],
    };
  },
  component: Editorial,
});

function Editorial() {
  const { page } = Route.useParams();
  return isPageSlug(page) ? <EditorialPage key={page} slug={page} /> : null;
}
