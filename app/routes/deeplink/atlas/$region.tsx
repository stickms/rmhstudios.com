import { createFileRoute, notFound } from '@tanstack/react-router';
import { RegionPage } from '@/components/deeplink/pages/RegionPage';
import { REGION_HEADS, deeplinkTitle, isRegionId } from '@/lib/deeplink/site';
import regionCss from '@/components/deeplink/styles/region.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// A specimen plate on the lapis: gilt line, one pigment per region.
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
