import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { BingoTool } from '@/components/toolbox/bingo/BingoTool';

export const Route = createFileRoute('/_site/tools/bingo')({
  head: definePage({
    path: '/tools/bingo',
    title: 'Bingo Card Maker and Caller, Free and Printable | RMH Studios',
    description:
      'Make custom word bingo cards or 75-ball and 90-ball number cards. Print them, save them as images, share a link to play on a phone, and call the game from the same page.',
  }),
  component: BingoTool,
});
