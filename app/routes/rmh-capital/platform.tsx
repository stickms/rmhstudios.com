import { createFileRoute } from '@tanstack/react-router';
import PlatformPage from '@/components/rmh-capital/PlatformPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/platform';
const TITLE = 'Our platform — RMH Capital';
const DESC = 'Six businesses that stay with a company from first funding to its sale.';

export const Route = createFileRoute('/rmh-capital/platform')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: PlatformPage,
});
