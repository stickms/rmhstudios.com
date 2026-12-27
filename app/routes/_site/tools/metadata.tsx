import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { MetadataTool } from '@/components/toolbox/metadata/MetadataTool';

export const Route = createFileRoute('/_site/tools/metadata')({
  head: definePage({
    path: '/tools/metadata',
    title: 'Metadata Editor for Music, Books and Photos | RMH Studios',
    description:
      'Edit the tags, covers and track numbers of whole albums, book covers, photo dates and locations, and video, PDF and Word details in your browser. Nothing is uploaded.',
  }),
  component: MetadataTool,
});
