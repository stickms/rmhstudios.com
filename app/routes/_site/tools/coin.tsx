import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CoinTool } from '@/components/toolbox/coin/CoinTool';

export const Route = createFileRoute('/_site/tools/coin')({
  head: definePage({
    path: '/tools/coin',
    title: "Coin Flip and Random Number | RMH Studios",
    description:
      "Flip one or many coins, get a yes or no answer, or draw random numbers with or without repeats.",
  }),
  component: CoinTool,
});
