import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { ColorTool } from '@/components/toolbox/color/ColorTool';

export const Route = createFileRoute('/_site/tools/color')({
  head: definePage({
    path: '/tools/color',
    title: "Color Converter and Palette Generator | RMH Studios",
    description:
      "Convert colours between HEX, RGB, HSL and OKLCH, and generate shades and matching colour schemes.",
  }),
  component: ColorTool,
});
