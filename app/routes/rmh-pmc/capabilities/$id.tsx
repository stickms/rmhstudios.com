import { createFileRoute, notFound } from '@tanstack/react-router';
import { UmbrellaPage } from '@/components/rmh-pmc/UmbrellaPage';
import { UMBRELLA_NAMES, isUmbrellaId } from '@/components/rmh-pmc/capabilities';
import { buildCanonical, buildMeta } from '@/lib/seo';

/** English summaries for the document head; the page itself is translated. */
const SUMMARIES = {
  'special-operations':
    'Five regiments, each one branch of special operations. Every operator in every regiment is elite.',
  intelligence: 'The Department of Internal Intelligence reads movement, communications and property records, and hands over locations.',
  influence: 'The Department of Propaganda writes the account of events. It is always ready before the events are.',
  'protective-services': 'We keep principals alive and moving, and sites standing. Quiet is the outcome.',
  'sovereign-solutions': 'One quiet relationship for states reshaping their security posture from the ground up.',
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
        title: `${UMBRELLA_NAMES[params.id].name} — RMH PMC`,
        description: SUMMARIES[params.id],
        path,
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
