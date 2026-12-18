import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CompressTool } from '@/components/toolbox/convert/CompressTool';

export const Route = createFileRoute('/_site/tools/compress')({
  head: definePage({
    path: '/tools/compress',
    title: 'File Compressor | RMH Studios',
    description:
      'Make videos, sound, GIFs and photos smaller or resize them, fit them under a size, or pack any files into a ZIP or GZIP, in your browser. Nothing is uploaded.',
  }),
  component: CompressTool,
});
