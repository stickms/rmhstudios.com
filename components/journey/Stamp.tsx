import { useTranslation } from 'react-i18next';
import { Numeral } from '@/components/today/Numeral';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { TIER_COLORS, type AchievementTier } from '@/lib/achievements/catalog';
import { percent } from '@/lib/achievements/tracking';
import { rosette, STAMP, STAMP_EDGE } from './stamps';

export interface StampOf {
  id: string;
  name: string;
  tier: AchievementTier;
  target: number;
  progress: number;
  coinReward: number;
  secret: boolean;
  unlocked: boolean;
}

export function useTierName(): (tier: AchievementTier) => string {
  const { t } = useTranslation('feed');
  return (tier) =>
    ({
      bronze: t('achievement-tier-bronze', { defaultValue: 'Bronze' }),
      silver: t('achievement-tier-silver', { defaultValue: 'Silver' }),
      gold: t('achievement-tier-gold', { defaultValue: 'Gold' }),
      platinum: t('achievement-tier-platinum', { defaultValue: 'Platinum' }),
    })[tier];
}

/**
 * One achievement as a postage stamp: its own engraving, its tier in words and in ink, and its coins as the price. A
 * stamp still to come is the space it leaves in the album, the edge inked as far as you have got.
 */
export function Stamp({ of: a }: { of: StampOf }) {
  const fmt = useLocaleFormat();
  const tierName = useTierName();
  const hidden = a.secret && !a.unlocked;
  const done = a.target > 1 ? percent(a.progress, a.target) / 100 : 0;
  return (
    <span className="jy-stamp" data-unlocked={a.unlocked || undefined} style={{ '--tier': TIER_COLORS[a.tier] } as React.CSSProperties}>
      <svg viewBox={`0 0 ${STAMP.width} ${STAMP.height}`} aria-hidden="true" focusable="false">
        <path className="jy-stamp__edge" d={STAMP_EDGE} />
        {a.unlocked ? (
          <g className="jy-stamp__print" transform="translate(50 50)">
            {rosette(a.id).map((d, i) => (
              <path key={i} d={d} />
            ))}
          </g>
        ) : (
          done > 0 && (
            <path
              className="jy-stamp__inked"
              d={STAMP_EDGE}
              pathLength={1}
              style={{ '--done': done } as React.CSSProperties}
            />
          )
        )}
      </svg>
      <span className="jy-stamp__price" aria-hidden="true">
        {hidden ? '?' : <Numeral text={fmt.number(a.coinReward)} />}
      </span>
      {!hidden && <span className="jy-stamp__tier">{tierName(a.tier)}</span>}
    </span>
  );
}
