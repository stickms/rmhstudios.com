import { createFileRoute, notFound } from '@tanstack/react-router';
import { EditorialPage } from '@/components/rmh-cars/EditorialPage';
import faresCss from '@/components/rmh-cars/pages/fares.css?url';
// The tariff's receipt face (Cutive Mono) and its stylesheet belong to the fares record alone.
import faresFonts from '@/app/fonts/rmh-cars-fares.css?url';
import cutiveLatin from '@/app/fonts/vendor/@fontsource/cutive-mono/files/cutive-mono-latin-400-normal.woff2?url';
import heritageCss from '@/components/rmh-cars/pages/heritage.css?url';
import ownershipCss from '@/components/rmh-cars/pages/ownership.css?url';
import safetyCss from '@/components/rmh-cars/pages/safety.css?url';
import rideshareCss from '@/components/rmh-cars/pages/rideshare.css?url';
// Each page's own faces: stylesheet and one preload, linked by that page's route head only.
import heritageFonts from '@/app/fonts/rmh-cars-heritage.css?url';
import ownershipFonts from '@/app/fonts/rmh-cars-ownership.css?url';
import safetyFonts from '@/app/fonts/rmh-cars-safety.css?url';
import rideshareFonts from '@/app/fonts/rmh-cars-rideshare.css?url';
import besleyLatin from '@/app/fonts/vendor/@fontsource-variable/besley/files/besley-latin-wght-normal.woff2?url';
import bevanLatin from '@/app/fonts/vendor/@fontsource/bevan/files/bevan-latin-400-normal.woff2?url';
import atkinsonLatin from '@/app/fonts/vendor/@fontsource/atkinson-hyperlegible/files/atkinson-hyperlegible-latin-700-normal.woff2?url';
import sairaLatin from '@/app/fonts/vendor/@fontsource/saira-extra-condensed/files/saira-extra-condensed-latin-800-normal.woff2?url';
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
    const page = (fonts: string, face: string, css: string) => [
      { rel: 'stylesheet', href: fonts },
      preloadFont(face),
      { rel: 'stylesheet', href: css },
    ];
    const own =
      params.page === 'fares'
        ? page(faresFonts, cutiveLatin, faresCss)
        : params.page === 'heritage'
          ? page(heritageFonts, besleyLatin, heritageCss)
          : params.page === 'ownership'
            ? page(ownershipFonts, bevanLatin, ownershipCss)
            : params.page === 'safety'
              ? page(safetyFonts, atkinsonLatin, safetyCss)
              : page(rideshareFonts, sairaLatin, rideshareCss);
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
