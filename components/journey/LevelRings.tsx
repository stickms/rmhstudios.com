import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Numeral } from '@/components/today/Numeral';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { LevelInfo } from '@/lib/battlepass/battlepass.contract';
import { xpForLevel } from '@/lib/xp/levels';
import { levelAt, placeRing, RADIUS, RING_PATH, ringsFor, SIZE } from './rings';

/**
 * The level as the end of a log. A ring closes with each level, the lines between are the XP it took, and the bark, the
 * next level, inks its way round as you earn it.
 */
export function LevelRings({ level, coins }: { level: LevelInfo; coins: number }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const [under, setUnder] = useState<number | null>(null);
  const { unit, rings } = ringsFor(level.xp, level.level);
  const left = level.xpForNextLevel - level.xpIntoLevel;

  const read = (e: React.PointerEvent<SVGSVGElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const scale = SIZE / box.width;
    const away = Math.hypot((e.clientX - box.left) * scale - SIZE / 2, (e.clientY - box.top) * scale - SIZE / 2) / RADIUS;
    setUnder(away > 1.04 ? null : levelAt(away, level.level));
  };

  return (
    <section className="jy-level" aria-labelledby="jy-level-title">
      <svg
        className="jy-rings"
        viewBox={`0 0 ${SIZE} ${SIZE}`}
        aria-hidden="true"
        focusable="false"
        onPointerMove={read}
        onPointerLeave={() => setUnder(null)}
      >
        <defs>
          <path id="jy-ring" d={RING_PATH} pathLength={1} />
        </defs>
        <use href="#jy-ring" className="jy-ring jy-ring--bark" transform={placeRing(1)} />
        {rings.map((r) => (
          <use
            key={`${r.level ?? 'x'}-${r.at}`}
            href="#jy-ring"
            className="jy-ring"
            data-level={r.level ?? undefined}
            data-under={(r.level !== null && r.level === under) || undefined}
            transform={placeRing(r.at)}
            style={{ '--at': r.at } as React.CSSProperties}
          />
        ))}
        <path
          className="jy-ring jy-ring--next"
          d={RING_PATH}
          pathLength={1}
          transform={placeRing(1)}
          style={{ '--done': level.progress } as React.CSSProperties}
        />
      </svg>
      <div className="jy-level__words">
        <h2 className="jy-level__title" id="jy-level-title">
          <span className="t-label">{t('level-word', { defaultValue: 'Level' })}</span>{' '}
          <Numeral className="jy-level__number" text={fmt.number(level.level)} />
        </h2>
        <p className="jy-level__next">
          {t('level-left', {
            defaultValue: '{{xp}} XP to level {{next}}',
            xp: fmt.number(left),
            next: fmt.number(level.level + 1),
          })}
        </p>
        <p className="t-body jy-level__read text-site-text-muted">
          {under !== null && under > 0
            ? t('level-under', {
                defaultValue: 'Level {{level}} closed at {{xp}} XP',
                level: fmt.number(under),
                xp: fmt.number(xpForLevel(under)),
              })
            : unit
              ? t('level-unit', { defaultValue: '{{total}} XP in all, a line for every {{unit}}', total: fmt.number(level.xp), unit: fmt.number(unit) })
              : t('level-total', { defaultValue: '{{total}} XP in all', total: fmt.number(level.xp) })}
        </p>
        <p className="jy-level__coins">
          <CoinIcon className="size-4" />
          {t('level-coins', {
            defaultValue_one: '{{formatted}} coin',
            defaultValue_other: '{{formatted}} coins',
            count: coins,
            formatted: fmt.number(coins),
          })}
        </p>
      </div>
    </section>
  );
}
