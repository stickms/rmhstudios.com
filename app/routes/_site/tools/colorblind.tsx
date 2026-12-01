import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { ColorBlindTool } from '@/components/toolbox/colorblind/ColorBlindTool';

export const Route = createFileRoute('/_site/tools/colorblind')({
  head: definePage({
    path: '/tools/colorblind',
    title: "Color Blindness Simulator | RMH Studios",
    description:
      "See colours and pictures as people with protanopia, deuteranopia, tritanopia or no colour vision see them.",
  }),
  component: ColorBlindTool,
});
