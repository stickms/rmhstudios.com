import { createFileRoute, notFound } from '@tanstack/react-router';
import mathFont from '@/app/fonts/vendor/upstream/stix-two-math/files/stix-two-math-dl-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { CapabilityPage } from '@/components/deeplink/pages/CapabilityPage';
import { CAPABILITY_HEADS, deeplinkTitle, isCapabilityId } from '@/lib/deeplink/site';
import capabilityCss from '@/components/deeplink/styles/capability.css?url';
import figuresCss from '@/components/deeplink/styles/figures.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// A folio of the book of receipts; the face is the thread's.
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
        preloadFont(mathFont),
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
