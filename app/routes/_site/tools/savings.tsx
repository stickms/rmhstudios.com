import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { SavingsTool } from '@/components/toolbox/savings/SavingsTool';

export const Route = createFileRoute('/_site/tools/savings')({
  head: definePage({
    path: '/tools/savings',
    title: "Compound Interest and Savings Calculator | RMH Studios",
    description:
      "See how savings grow with monthly contributions and compound interest, or work out how much to save each month to reach a goal.",
  }),
  component: SavingsTool,
});
