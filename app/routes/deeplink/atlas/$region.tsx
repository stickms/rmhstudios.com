import { createFileRoute, notFound } from '@tanstack/react-router';
import { RegionPage } from '@/components/deeplink/pages/RegionPage';
import { REGION_HEADS, deeplinkTitle, isRegionId } from '@/lib/deeplink/site';
import regionCss from '@/components/deeplink/styles/region.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import fontsCss from '@/app/fonts/deeplink-region.css?url';
import oldStandard from '@/app/fonts/vendor/@fontsource/old-standard-tt/files/old-standard-tt-latin-700-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// A nineteenth-century plate: Old Standard TT, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/atlas/$region')({
  beforeLoad: ({ params }) => {
    if (!isRegionId(params.region)) throw notFound();
  },
  head: ({ params }) => {
    if (!isRegionId(params.region)) return {};
    const path = `/deeplink/atlas/${params.region}`;
    const head = REGION_HEADS[params.region];
    return {
      meta: buildMeta({
        title: deeplinkTitle(head.title),
        description: head.description,
        path,
        image: ogCardPath('section', 'deeplink'),
      }),
      links: [
        buildCanonical(path),
        { rel: 'stylesheet', href: fontsCss },
        preloadFont(oldStandard),
        { rel: 'stylesheet', href: refsCss },
        { rel: 'stylesheet', href: regionCss },
      ],
    };
  },
  component: Region,
});

function Region() {
  const { region } = Route.useParams();
  return isRegionId(region) ? <RegionPage key={region} id={region} /> : null;
}
