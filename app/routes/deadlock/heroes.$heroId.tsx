import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, heroLoader, metaSearch } from '@features/deadlock/ui/route-loaders';
import { HeroPage } from '@features/deadlock/ui/HeroPage';

export const Route = createFileRoute('/deadlock/heroes/$heroId')({
  validateSearch: metaSearch,
  loader: heroLoader,
  head: definePage<{ name: string } | undefined, { heroId: string }>({
    path: ({ params }) => `/deadlock/heroes/${params.heroId}`,
    imageAlt: STACK_CARD_ALT,
    title: ({ loaderData }) => `${loaderData?.name ?? 'Hero'} | RMH Deadlock`,
    description: ({ loaderData }) =>
      `${loaderData?.name ?? 'A hero'} in Deadlock: win rate, matchups, items, ability order and builds.`,
  }),
  component: function HeroRoute() {
    const { heroId } = Route.useParams();
    return <HeroPage key={heroId} heroId={heroId} />;
  },
});
