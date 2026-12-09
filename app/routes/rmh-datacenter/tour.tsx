import { createFileRoute } from '@tanstack/react-router';
import TourPage from '@/components/rmh-datacenter/TourPage';
import pageCss from '@/components/rmh-datacenter/pages/tour.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/tour';
const TITLE = 'Hall tour — RMH Datacenter';
const DESC =
  'Walk an RMH campus door by door: lobby, mantrap, data hall, cage, meet-me room, electrical rooms, plant and the NOC, with the figures an engineer would show you.';

export const Route = createFileRoute('/rmh-datacenter/tour')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: TourPage,
});
