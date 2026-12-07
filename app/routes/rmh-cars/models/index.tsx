import { createFileRoute } from '@tanstack/react-router';
import { ShowroomPage } from '@/components/rmh-cars/ShowroomPage';
import modelsCss from '@/components/rmh-cars/pages/models.css?url';
// Pathway Extreme (the drawing office's condensed caps) belongs to this page alone; its Latin file is preloaded.
import fontsCss from '@/app/fonts/rmh-cars-models.css?url';
import pathwayLatin from '@/app/fonts/vendor/@fontsource-variable/pathway-extreme/files/pathway-extreme-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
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
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(pathwayLatin),
      { rel: 'stylesheet', href: modelsCss },
    ],
  }),
  component: ShowroomPage,
});
