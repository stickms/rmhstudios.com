/**
 * RMHHomes, rent split: the floor plan. Each room is a rectangle sized by what it pays (a squarified treemap), so a
 * bigger or better room reads as a bigger piece of the rent before any number is read. The figures are text inside it.
 */
import { useTranslation } from 'react-i18next';
import { squarify } from '@/lib/homes/treemap';
import { currentDocumentLocale, formatNumber } from '@/lib/core/format';

export interface PlanRoom {
  name: string;
  cents: number;
}

const money = (cents: number) => formatNumber(cents / 100, currentDocumentLocale(), { style: 'currency', currency: 'USD' });

export function PlanMap({ rooms }: { rooms: readonly PlanRoom[] }) {
  const { t } = useTranslation('c-homes');
  const rects = squarify(rooms.map((r) => r.cents), 1.7, 1);
  const total = rooms.reduce((a, r) => a + r.cents, 0);
  if (total <= 0) return null;
  return (
    <figure className="sp-plan" aria-label={t('plan-label', { defaultValue: 'Floor plan: each room drawn as big as its share of the rent' })}>
      <div className="sp-plan-box">
        {rects.map((r, i) => {
          const room = rooms[i];
          if (!room || r.w === 0) return null;
          return (
            <div
              key={i}
              className="sp-room"
              style={{ insetInlineStart: `${r.x * 100}%`, insetBlockStart: `${r.y * 100}%`, inlineSize: `${r.w * 100}%`, blockSize: `${r.h * 100}%`, ['--n' as string]: i }}
            >
              <span dir="auto" className="sp-room-name">
                {room.name || `#${i + 1}`}
              </span>
              <b>{money(room.cents)}</b>
              <small>{Math.round((room.cents / total) * 100)}%</small>
            </div>
          );
        })}
      </div>
    </figure>
  );
}
