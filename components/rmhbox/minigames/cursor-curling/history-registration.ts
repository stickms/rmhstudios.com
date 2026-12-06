/**
 * Cursor Curling's history display. Registered from the history route (app tier) rather than from
 * lib/rmhbox/history-display-registrations.ts, so lib does not gain another import of a component.
 */

import { lazy } from 'react';
import { registerHistoryDisplay, type GameLog } from '@/lib/rmhbox/history-display-registry';

const CursorCurlingHistoryDetail = lazy(() => import('./CursorCurlingHistoryDetail'));

export function registerCursorCurlingHistory(): void {
  registerHistoryDisplay({
    minigameId: 'cursor-curling',
    DetailComponent: CursorCurlingHistoryDetail,
    searchableFields: [
      {
        key: 'playerNames',
        label: 'Player Names',
        extract: (log: GameLog) => log.players.map((p) => p.userName).filter(Boolean),
      },
    ],
    filterableFields: [],
    getSummary: (log: GameLog) => {
      const ends = log.actions.filter((a) => a.type === 'end_result').length;
      return `${ends} ends — Physics`;
    },
  });
}
