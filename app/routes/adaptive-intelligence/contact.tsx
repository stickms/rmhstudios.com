import { createFileRoute } from '@tanstack/react-router';
import ContactPage from '@/components/rmhtech/pages/ContactPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/contact';
const TITLE = 'Request access — Adaptive Intelligence';
const DESC = 'Request early access to the Emulator, or write to the team.';

export const Route = createFileRoute('/adaptive-intelligence/contact')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: ContactPage,
});
