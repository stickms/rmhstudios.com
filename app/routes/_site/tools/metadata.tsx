import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { MetadataTool } from '@/components/toolbox/metadata/MetadataTool';

export const Route = createFileRoute('/_site/tools/metadata')({
  head: definePage({
    path: '/tools/metadata',
    title: 'Metadata Editor for Music, Books and Photos | RMH Studios',
    description:
      'Edit tags in your browser: whole albums with one cover and track numbers, EPUB covers, photo dates and locations, video, PDF and Word details. Nothing is uploaded.',
  }),
  component: MetadataTool,
});
