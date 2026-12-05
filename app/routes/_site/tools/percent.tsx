import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { PercentTool } from '@/components/toolbox/percent/PercentTool';

export const Route = createFileRoute('/_site/tools/percent')({
  head: definePage({
    path: '/tools/percent',
    title: "Percentage Calculator | RMH Studios",
    description:
      "Percent of a number, what percent one number is of another, percent change, adding or removing a percentage, and working backwards.",
  }),
  component: PercentTool,
});
