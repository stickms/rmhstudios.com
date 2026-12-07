import { createFileRoute } from '@tanstack/react-router';
import FieldsPage from '@/components/rmh-research/FieldsPage';
import { buildMeta, buildCanonical } from '@/lib/seo';
import fieldsCss from '@/components/rmh-research/pages/fields.css?url';
// Encode Sans (width axis) sets the plot labels and is loaded by this route only (see lib/fonts/self-hosted.ts).
import encodeCss from '@/app/fonts/rmh-research-fields.css?url';
import encodeLatin from '@/app/fonts/vendor/@fontsource-variable/encode-sans/files/encode-sans-latin-standard-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rmh-research/fields';
const TITLE = 'Fields — RMH Research';
const DESC =
  'The twelve fields RMH Research publishes in, from mathematics and physics to medicine, psychology and the social sciences, grouped in four divisions.';

export const Route = createFileRoute('/rmh-research/fields/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: encodeCss }, preloadFont(encodeLatin), { rel: 'stylesheet', href: fieldsCss }],
  }),
  component: FieldsPage,
});
