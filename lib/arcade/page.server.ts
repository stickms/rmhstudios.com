/**
 * What `/arcade` draws on its first render: today's three challenges, with the viewer's progress and streak when they
 * are signed in, and their ranked standings. The challenges are a pure function of the UTC day, so a signed-out visitor
 * sees the same board with nothing filled in.
 */
import { openBoard, type ArcadeBoard } from '@/lib/arcade/board';
import { orFallback } from '@/lib/errors/settle';
import { countPendingTrades } from '@/lib/cards/trades.server';
import { getArcadeState } from '@/lib/game/results.server';
import { getRankedOverview } from '@/lib/ranked.server';

export interface ArcadePageData {
  signedIn: boolean;
  /** The day's board. Signed out, or when the read failed, every challenge is at zero and `streak` is null. */
  board: ArcadeBoard;
  ranked: {
    games: { id: string; name: string }[];
    ratings: { game: string; rating: number; wins: number; losses: number }[];
    /** Challenges from other players waiting for an answer. */
    incoming: number;
  };
  /** Trade offers waiting, for the count beside COMMUNITY in the top bar. */
  pendingTrades: number;
}

export async function getArcadePage(viewerId: string | null): Promise<ArcadePageData> {
  const [state, ranked, pendingTrades] = await Promise.all([
    viewerId ? orFallback(getArcadeState(viewerId), null, { source: 'route:arcade-board' }) : null,
    orFallback(getRankedOverview(viewerId), null, { source: 'route:arcade-ranked' }),
    viewerId ? orFallback(countPendingTrades(viewerId), 0, { source: 'route:arcade-trades' }) : 0,
  ]);
  return {
    signedIn: !!viewerId,
    board: state ?? openBoard(),
    ranked: {
      games: (ranked?.games ?? []).map((g) => ({ id: g.id, name: g.name })),
      ratings: (ranked?.ratings ?? []).map((r) => ({
        game: r.game,
        rating: r.rating,
        wins: r.wins,
        losses: r.losses,
      })),
      incoming: ranked?.incoming.length ?? 0,
    },
    pendingTrades,
  };
}
