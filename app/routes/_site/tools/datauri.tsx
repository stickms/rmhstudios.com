import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { DataUriTool } from '@/components/toolbox/datauri/DataUriTool';

export const Route = createFileRoute('/_site/tools/datauri')({
  head: definePage({
    path: '/tools/datauri',
    title: "Base64 Image and SVG Optimizer | RMH Studios",
    description:
      "Turn a picture into a data URI, turn a data URI back into a picture, and shrink SVG files.",
  }),
  component: DataUriTool,
});
