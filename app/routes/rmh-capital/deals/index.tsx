import { createFileRoute } from '@tanstack/react-router';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/deals';
const TITLE = 'Deals — RMH Capital';
const DESC =
  "Transactions RMH Capital has announced: RMHCombinator's $50 private investment in public equity in RMH Studios, the all-stock combination of AMD and Nvidia to form NvidiAMD, and Bain Capital's acquisition of Tibetan Buddhism, financed by the Senior Secured Enlightenment Facility. RMH Capital is a work of satire; the transactions are fictional.";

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
