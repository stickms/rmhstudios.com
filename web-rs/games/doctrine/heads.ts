/**
 * The head of each of this app's addresses (`scripts/web-rs/play.ts`): what its route file under `app/routes/` gives
 * `head()`, on top of the layout's. `tests/heads.rs` holds the words to those files.
 */
import { buildCanonical, buildMeta, noindexHead } from '@/lib/seo';
import { appRouteHead } from '@/lib/seo-catalog';

const indexed = (path: string, title: string, description: string) => ({
  meta: buildMeta({ title, description, path }),
  links: [buildCanonical(path)],
});

export default {
  /** `app/routes/strategies.tsx`. */
  layout: appRouteHead('rmh-strategies'),
  /** By path; a `*` is one word of it. */
  pages: {
    '/strategies/incidents': indexed(
      '/strategies/incidents',
      'Incidents | RMH Strategies | RMH Studios',
      'Live incident reports and community notices for RMH Strategies.',
    ),
    '/strategies/sahur': indexed(
      '/strategies/sahur',
      'Sahur | RMH Strategies | RMH Studios',
      'Countdown to the next sahur window in RMH Strategies.',
    ),
    '/strategies/puzzles': indexed(
      '/strategies/puzzles',
      'Puzzles | RMH Strategies | RMH Studios',
      'Daily and practice puzzles for RMH Strategies.',
    ),
    '/strategies/puzzles/archive': indexed(
      '/strategies/puzzles/archive',
      'Puzzle Archive | RMH Strategies | RMH Studios',
      'Replay past RMH Strategies puzzles.',
    ),
    '/strategies/puzzles/leaderboard': indexed(
      '/strategies/puzzles/leaderboard',
      'Puzzle Leaderboard | RMH Strategies | RMH Studios',
      'Top solvers across RMH Strategies puzzles.',
    ),
    '/strategies/puzzles/*': noindexHead('Strategies Puzzle'),
    '/strategies/profile': noindexHead(
      'Strategies Profile',
      'Your profile in RMH Strategies, with your XP, rank and reputation.',
    ),
    '/strategies/profile/reputation': noindexHead(
      'Strategies Reputation',
      "Your reputation in RMH Strategies, and the leaderboard of everyone's.",
    ),
    '/strategies/profile/settings': noindexHead(
      'Strategies Settings',
      'Your time zone for Sahur Mode, your tier and your other RMH Strategies settings.',
    ),
    '/strategies/profile/xp': noindexHead(
      'Strategies XP Breakdown',
      'Where your RMH Strategies XP came from, source by source.',
    ),
    '/strategies/safehouse': noindexHead(
      'Safehouse',
      'Work in progress from RMH Strategies, shown to members by clearance level.',
    ),
    '/strategies/safehouse/drops': noindexHead(
      'Safehouse Drops',
      'Features shown to RMH Strategies members before they are announced to anyone else.',
    ),
    '/strategies/safehouse/recruit': noindexHead(
      'Safehouse Recruiting',
      'Invite people to RMH Strategies with a personal link, and earn XP when they join.',
    ),
  },
};
