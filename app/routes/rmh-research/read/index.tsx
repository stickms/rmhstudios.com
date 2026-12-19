import { createFileRoute } from '@tanstack/react-router';
import ReadPlace from '@/components/rmh-research/places/ReadPlace';
import readerCss from '@/components/rmh-research/pages/reader.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/read';

export const Route = createFileRoute('/rmh-research/read/')({
  // `?own=1` is the reader for a PDF the visitor has (a leaf); without it the address is the Free to read place.
  // The router reads `?own=1` as the number 1 and writes the number back as `own=1` (a string '1' would be quoted).
  validateSearch: (search: Record<string, unknown>): { own?: 1 } => (search.own === 1 || search.own === '1' ? { own: 1 } : {}),
  head: () => ({
    meta: buildMeta({
      title: 'Read a PDF | RMH Research',
      description: 'Open a PDF from your device in the RMH Research reader. The file stays in your browser and is never uploaded.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: readerCss }],
  }),
  component: ReadPlace,
});
