import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { DiscountTool } from '@/components/toolbox/discount/DiscountTool';

export const Route = createFileRoute('/_site/tools/discount')({
  head: definePage({
    path: '/tools/discount',
    title: "Discount and Sale Price Calculator | RMH Studios",
    description:
      "Work out a sale price with one or two discounts and sales tax, and see how much you save.",
  }),
  component: DiscountTool,
});
