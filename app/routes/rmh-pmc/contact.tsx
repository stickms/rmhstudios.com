import { createFileRoute } from '@tanstack/react-router';
import ContactPage from '@/components/rmh-pmc/ContactPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-pmc/contact';
const TITLE = 'Contact — RMH PMC';
const DESC =
  'Open a channel with RMH PMC. Route an inquiry to operations, intelligence, protective services, selection or media. Vetting is mandatory.';

export const Route = createFileRoute('/rmh-pmc/contact')({
  validateSearch: (search: Record<string, unknown>): { type?: string } => ({
    type: typeof search.type === 'string' ? search.type : undefined,
  }),
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: ContactRoute,
});

function ContactRoute() {
  const { type } = Route.useSearch();
  return <ContactPage initialType={type} />;
}
