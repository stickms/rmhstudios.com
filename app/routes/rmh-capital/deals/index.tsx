import { createFileRoute } from '@tanstack/react-router';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/deals';
const TITLE = 'Transactions — RMH Capital';
const DESC =
  'RMH Capital advised on the $955 billion NvidiAMD combination, a $225 million budget reduction, a $35 million facility and a $50 PIPE.';

export const Route = createFileRoute('/rmh-capital/deals/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  // The journey shows this address: the RMH Capital layout renders it, open at the deals chapter, and keeps it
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
