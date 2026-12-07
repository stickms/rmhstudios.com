import { createFileRoute, notFound } from '@tanstack/react-router';
import { CapabilityPage } from '@/components/deeplink/pages/CapabilityPage';
import { CAPABILITY_HEADS, deeplinkTitle, isCapabilityId } from '@/lib/deeplink/site';
import capabilityCss from '@/components/deeplink/styles/capability.css?url';
import figuresCss from '@/components/deeplink/styles/figures.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import fontsCss from '@/app/fonts/deeplink-capability.css?url';
import firaBold from '@/app/fonts/vendor/@fontsource/fira-sans/files/fira-sans-latin-700-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// A laboratory protocol: Fira Sans for the heads and step numerals, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/capabilities/$id')({
  beforeLoad: ({ params }) => {
    if (!isCapabilityId(params.id)) throw notFound();
  },
  head: ({ params }) => {
    if (!isCapabilityId(params.id)) return {};
    const path = `/deeplink/capabilities/${params.id}`;
    const head = CAPABILITY_HEADS[params.id];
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
        preloadFont(firaBold),
        { rel: 'stylesheet', href: refsCss },
        { rel: 'stylesheet', href: figuresCss },
        { rel: 'stylesheet', href: capabilityCss },
      ],
    };
  },
  component: Capability,
});

function Capability() {
  const { id } = Route.useParams();
  return isCapabilityId(id) ? <CapabilityPage key={id} id={id} /> : null;
}
