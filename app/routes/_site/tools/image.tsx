import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { ImageTool } from '@/components/toolbox/image/ImageTool';

export const Route = createFileRoute('/_site/tools/image')({
  head: definePage({
    path: '/tools/image',
    title: "Image Compressor and Resizer | RMH Studios",
    description:
      "Shrink and resize pictures in your browser, convert between JPEG, WebP and PNG, and strip metadata. Nothing is uploaded.",
  }),
  component: ImageTool,
});
