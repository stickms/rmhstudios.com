import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { HomeTool } from '@/components/toolbox/home/HomeTool';

export const Route = createFileRoute('/_site/tools/home')({
  head: definePage({
    path: '/tools/home',
    title: "Home Affordability and Rent vs Buy Calculator | RMH Studios",
    description:
      "Estimate the home price you can afford from your income, and compare renting with buying over the years you plan to stay.",
  }),
  component: HomeTool,
});
