import { createFileRoute } from '@tanstack/react-router';
import LocalReaderPage from '@/components/rmh-research/reader/LocalReaderPage';
import readerCss from '@/components/rmh-research/pages/reader.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/read';

export const Route = createFileRoute('/rmh-research/read/')({
  head: () => ({
    meta: buildMeta({
      title: 'Read a PDF | RMH Research',
      description: 'Open a PDF from your device in the RMH Research reader. The file stays in your browser and is never uploaded.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: readerCss }],
  }),
  component: LocalReaderPage,
});
