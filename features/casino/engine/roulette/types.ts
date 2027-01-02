import type { Bet, BetType } from './logic';

export type TablePhase = 'idle' | 'betting' | 'spinning' | 'results';

interface PlayerBetClient {
  type: BetType;
  numbers: number[];
  amount: number;
}

interface PlayerSeatClient {
  userId: string;
  userName: string;
  avatarUrl: string | null;
  seatIndex: number;
  bets: PlayerBetClient[];
  totalBetThisRound: number;
  lastPayout: number;
  sessionStats: SessionStats;
}

export interface SessionStats {
  totalBet: number;
  totalWon: number;
  roundsPlayed: number;
}

export interface TableStateSnapshot {
  tableId: string;
  phase: TablePhase;
  roundNumber: number;
  players: PlayerSeatClient[];
  bettingCountdown: number | null;
  lastResult: number | null;
  history: number[];
}

export interface SpinResultPayload {
  result: number;
}

export interface RoundResultPayload {
  result: number;
  payouts: {
    userId: string;
    payout: number;
    netGain: number;
  }[];
}
