import { createFileRoute } from '@tanstack/react-router';
import CreditsPage from '@/components/rmhtech/pages/CreditsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/credits';
const TITLE = 'Credits — Adaptive Intelligence';
const DESC = 'Every photograph and plate on the site, with its photographer, its licence and where it appears.';

export const Route = createFileRoute('/adaptive-intelligence/credits')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: CreditsPage,
});
