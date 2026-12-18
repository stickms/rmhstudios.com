import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { ClipTool } from '@/components/toolbox/convert/ClipTool';

export const Route = createFileRoute('/_site/tools/clip')({
  head: definePage({
    path: '/tools/clip',
    title: 'Video and GIF Clipper | RMH Studios',
    description:
      'Cut the part you want from a video, song or GIF in your browser, keep its format or save it as another, and fit it under a size. Nothing is uploaded.',
  }),
  component: ClipTool,
});
