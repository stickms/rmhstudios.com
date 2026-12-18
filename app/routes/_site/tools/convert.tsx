import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { ConvertTool } from '@/components/toolbox/convert/ConvertTool';

export const Route = createFileRoute('/_site/tools/convert')({
  head: definePage({
    path: '/tools/convert',
    title: 'File Converter | RMH Studios',
    description:
      'Convert video, audio, GIFs, pictures and data files in your browser. Pull the sound or frames from a video, turn a GIF into an MP4. Nothing is uploaded.',
  }),
  component: ConvertTool,
});
