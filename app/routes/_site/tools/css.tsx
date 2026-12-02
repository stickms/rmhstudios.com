import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CssTool } from '@/components/toolbox/css/CssTool';

export const Route = createFileRoute('/_site/tools/css')({
  head: definePage({
    path: '/tools/css',
    title: "CSS Generators: Shadow, Gradient, Flexbox and Fluid Type | RMH Studios",
    description:
      "Generate CSS for box shadows, gradients, border radius, flexbox layouts and fluid clamp() font sizes, with live previews.",
  }),
  component: CssTool,
});
