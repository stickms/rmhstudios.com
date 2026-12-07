import { createFileRoute, notFound } from '@tanstack/react-router';
import { CapabilityPage } from '@/components/deeplink/pages/CapabilityPage';
import { CAPABILITY_HEADS, deeplinkTitle, isCapabilityId } from '@/lib/deeplink/site';
import { legacyLinks } from '@/components/deeplink/legacy-head';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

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
      links: [buildCanonical(path), ...legacyLinks()],
    };
  },
  component: Capability,
});

function Capability() {
  const { id } = Route.useParams();
  return isCapabilityId(id) ? <CapabilityPage key={id} id={id} /> : null;
}
