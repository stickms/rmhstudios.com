import { createFileRoute } from '@tanstack/react-router';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/businesses';
const TITLE = 'Our Businesses — RMH Capital';
const DESC =
  'Six integrated businesses — investment banking, markets, corporate banking, venture capital, management consulting, and private equity — on one platform.';

export const Route = createFileRoute('/rmh-capital/businesses/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  // The journey shows this address: the RMH Capital layout renders it, open at the businesses chapter, and keeps it
  // mounted across the journey's four addresses (components/rmh-capital/Journey.tsx). The route itself renders nothing.
  component: JourneyAddress,
});

function JourneyAddress() {
  return null;
}
