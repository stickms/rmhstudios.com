/** The rules of voyages that need no database: whose word counts, and what it does. */
import type { Goods, HarbourErrorCode } from '@/lib/harbours/harbours.contract';
import { MAX_WORDS } from '@/lib/harbours/schema';

/** How long a ship is under way, each time. */
export const SAIL_MS = 10 * 60_000;
/** An offer that nobody answers for so long turns round. */
export const PATIENCE_MS = 7 * 24 * 60 * 60_000;

export type Side = 'from' | 'to';
export interface Terms {
  cargo: Goods;
  take: Goods;
  pay: Goods;
  state: string;
  turn: string;
  rev: number;
  dueAt: Date;
}
export interface Word {
  rev: number;
  say: 'agree' | 'offer' | 'end';
  take?: Goods | undefined;
  pay?: Goods | undefined;
}
export type Outcome =
  | {
      do: 'set';
      data: Partial<Pick<Terms, 'take' | 'pay' | 'state' | 'turn' | 'dueAt'>>;
    }
  | { do: 'said' }
  | {
      do: 'refuse';
      code: Extract<HarbourErrorCode, 'moved_on' | 'at_sea' | 'bad_input' | 'full'>;
    };

const other = (side: Side): Side => (side === 'from' ? 'to' : 'from');
export const sameGoods = (a: Goods, b: Goods): boolean =>
  Object.keys(a).length === Object.keys(b).length && Object.entries(a).every(([item, n]) => b[item] === n);

/** Is this what the last word already says? Then its answer was lost on the way, and it counts once. */
function alreadySaid(voyage: Terms, side: Side, word: Word): boolean {
  if (voyage.rev !== word.rev + 1) return false;
  if (word.say === 'agree') return voyage.state === 'agreed' && voyage.turn === side;
  if (word.say === 'end') return voyage.state === 'home';
  return (
    voyage.state === 'open' &&
    voyage.turn === other(side) &&
    sameGoods(voyage.take, word.take ?? {}) &&
    sameGoods(voyage.pay, word.pay ?? {})
  );
}

/** What a word of one side makes of a voyage. Every word that counts raises `rev` by one. */
export function answerTo(voyage: Terms, side: Side, word: Word, now: number): Outcome {
  if (alreadySaid(voyage, side, word)) return { do: 'said' };
  if (voyage.state !== 'open' || voyage.rev !== word.rev) return { do: 'refuse', code: 'moved_on' };
  const back = new Date(now + SAIL_MS);
  // Whoever sent it may call it back at any time, also while it is under way.
  if (word.say === 'end' && side === 'from') return { do: 'set', data: { state: 'home', dueAt: back } };
  if (side === 'to' && voyage.dueAt.getTime() > now) return { do: 'refuse', code: 'at_sea' };
  if (word.say === 'end') return { do: 'set', data: { state: 'home', dueAt: back } };
  if (voyage.turn !== side) return { do: 'refuse', code: 'moved_on' };
  if (word.say === 'agree') return { do: 'set', data: { state: 'agreed', dueAt: back } };
  if (voyage.rev >= MAX_WORDS) return { do: 'refuse', code: 'full' };
  const take = word.take ?? {};
  if (Object.entries(take).some(([item, n]) => n > (voyage.cargo[item] ?? 0)))
    return { do: 'refuse', code: 'bad_input' };
  return { do: 'set', data: { take, pay: word.pay ?? {}, turn: other(side) } };
}
