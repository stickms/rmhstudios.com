import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { AgeTool } from '@/components/toolbox/age/AgeTool';

export const Route = createFileRoute('/_site/tools/age')({
  head: definePage({
    path: '/tools/age',
    title: "Age and Birthday Calculator | RMH Studios",
    description:
      "Work out exact age in years, months and days, the weekday of birth and the days until the next birthday.",
  }),
  component: AgeTool,
});
