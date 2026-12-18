/**
 * When the sheet's folded corner steps aside (sheet-chrome.tsx). It hides while the page moves down and returns when
 * it moves up, so it never sits over a control at a page's top end edge on a narrow phone. Pure, so the rule is
 * tested: one number kept (where the last upward move began), one compared per scroll event, no frame loop.
 *
 *  - away: the page has moved down more than 24px since the last upward move and is past 160px;
 *  - back: any upward move of 8px, or the top of the page.
 */
export const CORNER_AWAY_AFTER = 24;
export const CORNER_AWAY_PAST = 160;
export const CORNER_BACK_AFTER = 8;

export interface CornerState {
  away: boolean;
  /** The way the page last moved: -1 up, 1 down, 0 not yet. */
  dir: -1 | 0 | 1;
  /** Where the page was when it last turned round (the top of an upward move, the foot of a downward one). */
  turn: number;
  /** The scroll position last seen. */
  last: number;
}

export const CORNER_START: CornerState = { away: false, dir: 0, turn: 0, last: 0 };

export function cornerStep(state: CornerState, y: number): CornerState {
  if (y === state.last) return state;
  const dir = y > state.last ? 1 : -1;
  // a turn of direction starts the count again from where the page was
  const turn = dir === state.dir ? state.turn : state.last;
  if (dir === 1) {
    const away = state.away || (y > CORNER_AWAY_PAST && y - turn > CORNER_AWAY_AFTER);
    return { away, dir, turn, last: y };
  }
  const back = turn - y >= CORNER_BACK_AFTER || y <= 0;
  return { away: back ? false : state.away, dir, turn, last: y };
}
