/**
 * s17-10 — the game-night part of the event composer: the games in order (2 to 12, tick to add, in the order picked) and
 * the minutes each game gets. Lazy: it reads the games catalogue, which the composer itself does not need.
 */
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { games } from '@/lib/catalog';
import { MAX_MINUTES_PER_GAME, MAX_NIGHT_GAMES, MIN_MINUTES_PER_GAME, MIN_NIGHT_GAMES } from '@/lib/events/game-night';

export interface GameNightFieldsProps {
  picked: string[];
  onPicked: (next: string[]) => void;
  minutes: string;
  onMinutes: (next: string) => void;
}

export default function GameNightFields({ picked, onPicked, minutes, onMinutes }: GameNightFieldsProps) {
  const { t } = useTranslation('game-nights');
  const minutesId = useId();
  const full = picked.length >= MAX_NIGHT_GAMES;
  return (
    <div className="flex flex-col gap-3">
      <fieldset className="flex flex-col gap-2">
        <legend className="t-label">
          {t('fields-games', {
            min: MIN_NIGHT_GAMES,
            max: MAX_NIGHT_GAMES,
            defaultValue: 'Games, in order ({{min}} to {{max}})',
          })}
        </legend>
        <div className="flex flex-wrap gap-x-4 gap-y-2">
          {games.map((g) => {
            const on = picked.includes(g.id);
            return (
              <label key={g.id} className="flex items-center gap-2 t-body">
                <Checkbox
                  checked={on}
                  disabled={!on && full}
                  onChange={(e) => onPicked(e.target.checked ? [...picked, g.id] : picked.filter((x) => x !== g.id))}
                />
                {g.title}
              </label>
            );
          })}
        </div>
        {picked.length > 0 && (
          <p className="t-meta">
            {t('fields-order', {
              games: picked.map((id) => games.find((g) => g.id === id)?.title ?? id).join(' → '),
              defaultValue: 'Order: {{games}}',
            })}
          </p>
        )}
      </fieldset>
      <label htmlFor={minutesId} className="flex flex-col gap-2 t-label">
        {t('fields-minutes', { defaultValue: 'Minutes per game' })}
        <Input
          id={minutesId}
          type="number"
          min={MIN_MINUTES_PER_GAME}
          max={MAX_MINUTES_PER_GAME}
          value={minutes}
          onChange={(e) => onMinutes(e.target.value)}
        />
      </label>
    </div>
  );
}
