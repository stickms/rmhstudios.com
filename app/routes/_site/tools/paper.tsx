import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { PaperTool } from '@/components/toolbox/paper/PaperTool';

export const Route = createFileRoute('/_site/tools/paper')({
  head: definePage({
    path: '/tools/paper',
    title: "Aspect Ratio and Paper Size Reference | RMH Studios",
    description:
      "Find the aspect ratio of a width and height, resize while keeping the shape, and look up paper sizes in millimetres, inches and pixels.",
  }),
  component: PaperTool,
});
