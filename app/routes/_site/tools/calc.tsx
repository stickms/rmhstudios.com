import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CalcTool } from '@/components/toolbox/calc/CalcTool';

export const Route = createFileRoute('/_site/tools/calc')({
  head: definePage({
    path: '/tools/calc',
    title: "Calculator Scratchpad | RMH Studios",
    description:
      "A calculator that works line by line, with named values, percentages and functions, like a notepad that does the sums.",
  }),
  component: CalcTool,
});
