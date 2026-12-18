import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CropTool } from '@/components/toolbox/convert/CropTool';

export const Route = createFileRoute('/_site/tools/crop')({
  head: definePage({
    path: '/tools/crop',
    title: 'Image, GIF and Video Cropper | RMH Studios',
    description:
      'Crop a picture, GIF or video in your browser to any shape, keep its format or save it as another, and fit it under a size. Nothing is uploaded.',
  }),
  component: CropTool,
});
