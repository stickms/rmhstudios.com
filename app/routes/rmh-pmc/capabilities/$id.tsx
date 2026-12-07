import { createFileRoute, notFound } from '@tanstack/react-router';
import { UmbrellaPage } from '@/components/rmh-pmc/UmbrellaPage';
import { isUmbrellaId } from '@/lib/rmh-pmc/umbrellas';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The head reads its English names and summaries from here, not from
// components/rmh-pmc/capabilities.ts: what a route touches outside its component
// lands in the entry bundle every page loads. The page itself is translated.
const NAMES = {
  'special-operations': 'Special Operations',
  intelligence: 'Intelligence',
  influence: 'Influence',
  'protective-services': 'Protective Services',
  'sovereign-solutions': 'Sovereign Solutions',
} as const;

const SUMMARIES = {
  'special-operations':
    'Five units, each built to end one kind of problem. Every operator is a warrior.',
  intelligence: 'The Department of Internal Intelligence reads movement, communications and property records, and hands over locations, without a committee or a memo.',
  influence: 'The Department of Propaganda writes the account of events before the events. The account is already out.',
  'protective-services': 'We keep principals alive and moving, and sites standing. Try us. Find out.',
  'sovereign-solutions': 'One relationship for states rebuilding their security from the ground up. The era of asking permission is over.',
} as const;

export const Route = createFileRoute('/rmh-pmc/capabilities/$id')({
  beforeLoad: ({ params }) => {
    if (!isUmbrellaId(params.id)) throw notFound();
  },
  head: ({ params }) => {
    if (!isUmbrellaId(params.id)) return {};
    const path = `/rmh-pmc/capabilities/${params.id}`;
    return {
      meta: buildMeta({
        title: `${NAMES[params.id]} — RMH PMC`,
        description: SUMMARIES[params.id],
        path,
        image: ogCardPath('section', 'rmh-pmc'),
      }),
      links: [buildCanonical(path)],
    };
  },
  component: Umbrella,
});

function Umbrella() {
  const { id } = Route.useParams();
  return isUmbrellaId(id) ? <UmbrellaPage key={id} id={id} /> : null;
}
