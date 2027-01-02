/**
 * Gabriel's Horn — the deck.
 *
 * Pure, dependency-free, and shared with the socket handler (which is why it is
 * its own file rather than part of the client store): 52 cards, four colours ×
 * thirteen ranks, no jokers. Ranks exist so a seven can exist; nothing else
 * reads them.
 */

import { COLORS, RANKS, type Card } from './constants';

/** A fresh, ordered deck. Ids are positional and stable for the life of a game. */
export function buildDeck(): Card[] {
  const deck: Card[] = [];
  let n = 0;
  for (const color of COLORS) {
    for (const rank of RANKS) {
      deck.push({
        id: `c${n++}`,
        color,
        rank,
      });
    }
  }
  return deck;
}

/**
 * Sort a hand the way a player would hold it: by colour, then rank, with the
 * sevens pulled to the front of their colour because they are the only rank
 * anyone is looking for.
 */
export function sortHand(cards: readonly Card[]): Card[] {
  const colorIndex = (card: Card): number => COLORS.indexOf(card.color);
  return [...cards].sort((a, b) => {
    if (a.color !== b.color) return colorIndex(a) - colorIndex(b);
    return a.rank - b.rank;
  });
}
