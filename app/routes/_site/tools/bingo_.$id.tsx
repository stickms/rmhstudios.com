/**
 * /tools/bingo/$id: one bingo set, to edit, print and play. `?card=3` is a player's own card, `?tab=` the part of the page
 * that is open. `noindex`: a set opens for whoever its owner chose, and its name is not put in the page's head.
 */
import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { BingoSetPage, type BingoTab } from '@/components/toolbox/bingo/BingoSetPage';

const TABS: readonly unknown[] = ['edit', 'print', 'play'] satisfies BingoTab[];

export const Route = createFileRoute('/_site/tools/bingo_/$id')({
  validateSearch: (search: Record<string, unknown>): { card?: number; tab?: BingoTab } => {
    const card = Number(search.card);
    return {
      ...(Number.isInteger(card) && card >= 1 && card <= 200 ? { card } : {}),
      ...(TABS.includes(search.tab) ? { tab: search.tab as BingoTab } : {}),
    };
  },
  head: definePage({
    path: ({ params }) => `/tools/bingo/${params.id}`,
    title: 'Bingo set | RMH Studios',
    description: 'A set of bingo cards to print, or to play and call on this page.',
    noIndex: true,
  }),
  component: BingoSetRoute,
});

function BingoSetRoute() {
  const { id } = Route.useParams();
  const { card, tab } = Route.useSearch();
  const navigate = Route.useNavigate();
  return (
    <BingoSetPage
      key={id}
      id={id}
      card={card === undefined ? null : card - 1}
      tab={tab ?? null}
      onTab={(next) => void navigate({ search: (now) => ({ ...now, tab: next }), replace: true })}
    />
  );
}
