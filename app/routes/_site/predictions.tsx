import { createFileRoute, notFound } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';

/**
 * Only Rust draws this page (`lib/rust-only/roots.ts`). The route stays for the links to it, which are typed by the
 * route tree, and for the shell's stylesheets, which Rust takes from the route.
 */
export const Route = createFileRoute('/_site/predictions')({
  head: () => ({
    meta: buildMeta({
      title: 'Predictions | RMH Studios',
      description:
        'Prediction markets, plus Plinko, Blackjack, Hold’em, Baccarat and Roulette, played with RMH Coins.',
      path: '/predictions',
    }),
    links: [buildCanonical('/predictions')],
  }),
  loader: () => {
    throw notFound();
  },
});
