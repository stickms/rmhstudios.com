/**
 * CursorCurlingHistoryDetail — the expanded history view of a Cursor Curling match: for each end the house with every
 * stone's final position, each stone's ring, distance from the button and points (the closest one marked), and the
 * final scores.
 */

import { useTranslation } from 'react-i18next';
import type { HistoryDetailProps } from '@/lib/rmhbox/history-display-registry';
import type { Zone } from '@/lib/rmhbox/cursor-curling/rules';
import Rink from './Rink';
import { zoneName } from './zone-names';

interface LoggedStone {
  userId: string;
  x: number;
  y: number;
  inPlay: boolean;
  zone: Zone;
  distance: number;
  points: number;
  closest: boolean;
}

interface LoggedEnd {
  end: number;
  stones: LoggedStone[];
}

function initialOf(name: string): string {
  return Array.from(name.trim())[0]?.toUpperCase() ?? '?';
}

export default function CursorCurlingHistoryDetail({ gameLog, currentUserId, players }: HistoryDetailProps) {
  const { t } = useTranslation('cursor-curling');
  const ends = gameLog.actions
    .filter((a) => a.type === 'end_result')
    .map((a) => a.payload as unknown as LoggedEnd)
    .filter((e) => Array.isArray(e.stones));
  const seatsLogged = gameLog.initialState?.seats;
  const seats = Array.isArray(seatsLogged) ? (seatsLogged as string[]) : gameLog.players.map((p) => p.userId);
  const nameOf = (userId: string) =>
    players.find((p) => p.userId === userId)?.userName ??
    gameLog.players.find((p) => p.userId === userId)?.userName ??
    userId;

  return (
    <div className="space-y-6" data-testid="cc-history-detail">
      {ends.map((end) => (
        <section key={end.end} aria-label={t('history-end', { defaultValue: 'End {{num}}', num: end.end })}>
          <h4 className="mb-2 text-sm font-semibold text-app-text">
            {t('history-end', { defaultValue: 'End {{num}}', num: end.end })}
          </h4>
          <div className="mb-2 max-w-48">
            <Rink
              crop="house"
              stones={end.stones}
              seatOf={(id) => Math.max(0, seats.indexOf(id))}
              initialOf={(id) => initialOf(nameOf(id))}
              label={t('history-house', {
                defaultValue: 'End {{num}}: where the stones stopped in the house.',
                num: end.end,
              })}
              closestUserIds={end.stones.filter((s) => s.closest).map((s) => s.userId)}
            />
          </div>
          <ul className="border-t border-app-border">
            {[...end.stones]
              .sort((a, b) => b.points - a.points)
              .map((s) => (
                <li
                  key={s.userId}
                  className={`flex flex-wrap items-center justify-between gap-x-3 border-b border-app-border py-1.5 text-xs ${
                    s.userId === currentUserId ? 'font-semibold text-app-text' : 'text-app-text-muted'
                  }`}
                >
                  <span className="min-w-0 flex-1 truncate" dir="auto">
                    <bdi>{nameOf(s.userId)}</bdi>
                  </span>
                  <span className="font-mono tabular-nums">
                    {s.inPlay
                      ? t('history-distance', {
                          defaultValue: '{{zone}}, {{distance}} px from the button',
                          zone: zoneName(t, s.zone),
                          distance: s.distance,
                        })
                      : zoneName(t, 'out')}
                    {s.closest ? ` · ${t('closest-mark', { defaultValue: 'Closest' })}` : ''}
                    {` · +${s.points}`}
                  </span>
                </li>
              ))}
          </ul>
        </section>
      ))}

      <section>
        <h4 className="mb-1 text-sm font-semibold text-app-text">
          {t('final-scores', { defaultValue: 'Final scores' })}
        </h4>
        <ul className="border-t border-app-border">
          {[...players]
            .sort((a, b) => a.rank - b.rank)
            .map((p) => (
              <li
                key={p.userId}
                className={`flex justify-between border-b border-app-border py-1.5 text-sm ${
                  p.userId === currentUserId ? 'font-semibold text-app-text' : 'text-app-text'
                }`}
              >
                <span dir="auto">
                  #{p.rank} <bdi>{p.userName}</bdi>
                </span>
                <span className="font-mono tabular-nums">{p.score}</span>
              </li>
            ))}
        </ul>
      </section>
    </div>
  );
}
