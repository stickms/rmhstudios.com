import { createFileRoute } from '@tanstack/react-router';
import { ShowroomPage } from '@/components/rmh-cars/ShowroomPage';
import modelsCss from '@/components/rmh-cars/pages/models.css?url';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-cars/models';

export const Route = createFileRoute('/rmh-cars/models/')({
  head: () => ({
    meta: buildMeta({
      title: 'The showroom | RMH Cars',
      description: 'All seven bodies of the RMH fleet, turnable in 3D and drawn to one scale, from the e-bike to the helicopter.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: modelsCss },
    ],
  }),
  component: ShowroomPage,
});
