import { createFileRoute } from '@tanstack/react-router';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/businesses';
const TITLE = 'Businesses — RMH Capital';
const DESC =
  'Venture Capital, Corporate Banking, Investment Banking, Markets, Management Consulting and Private Equity at RMH Capital.';

export const Route = createFileRoute('/rmh-capital/businesses/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  // The journey shows this address: the RMH Capital layout renders it, open at the businesses chapter, and keeps it
  // mounted across the journey's four addresses (components/rmh-capital/Journey.tsx). The route itself renders nothing.
  component: JourneyAddress,
  // Nothing is mounted beside the journey while a chapter address is pending: the router's default pending UI
  // would collapse the tape's scroll range and snap the reader to the start.
  pendingComponent: JourneyAddress,
  pendingMs: Number.POSITIVE_INFINITY,
});

function JourneyAddress() {
  return null;
}
