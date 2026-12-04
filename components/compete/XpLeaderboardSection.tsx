/**
 * The Leaderboard section of `/compete`: the global player (XP) leaderboard.
 *
 * It was the Leaderboard sub-tab of the Arcade Pass on `/arcade` until the
 * 2026-11-19 consolidation put every standings board on one page; `/leaderboard`
 * and `/arcade?sub=leaderboard` land here now. The board loads client-side the
 * first time the tab is opened, as it did there, and is kept for the life of the
 * page.
 */
import { useSession } from '@/components/Providers';
import { LeaderboardColumn } from '@/components/feed/LeaderboardColumn';

export function XpLeaderboardSection() {
  const { data: session } = useSession();
  // The column fetches the board itself and draws its scope tabs and subtitle from the first frame; only its rows wait.
  return <LeaderboardColumn signedIn={Boolean(session)} hideHeader />;
}
