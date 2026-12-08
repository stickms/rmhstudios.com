import { createFileRoute } from '@tanstack/react-router';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital';
const TITLE = 'RMH Capital — Capital, Advisory, and Intelligence Across the Full Company Arc';
const DESC =
  'RMH Capital is an integrated investment bank and financial platform partnering with founders, corporations, and institutions across investment banking, markets, corporate banking, venture, consulting, and private equity.';

export const Route = createFileRoute('/rmh-capital/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  // The journey shows this address: the RMH Capital layout renders it, open at the opening chapter, and keeps it
  // mounted across the journey's four addresses (components/rmh-capital/Journey.tsx). The route itself renders nothing.
  component: JourneyAddress,
});

function JourneyAddress() {
  return null;
}
