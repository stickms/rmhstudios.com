import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { BingoHome } from '@/components/toolbox/bingo/BingoHome';

export const Route = createFileRoute('/_site/tools/bingo')({
  head: definePage({
    path: '/tools/bingo',
    title: 'Bingo Card Maker and Caller, Free and Printable | RMH Studios',
    description:
      'Make sets of word bingo cards or 75-ball and 90-ball number cards. Edit them with other people, print them, share a link to play on a phone, and call the game from the same page.',
  }),
  component: BingoHome,
});
