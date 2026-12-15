/**
 * Hero portraits, rank badges and avatars, all served through the tracker's picture proxy. The asset table is
 * fetched once and kept for hours.
 */
import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { DeadlockAssets } from '@features/deadlock/engine/types';
import { assetsQuery } from './queries';

const EMPTY: DeadlockAssets = { heroes: {}, ranks: [], items: {} };

export function useAssets(): DeadlockAssets {
  const { data } = useQuery(assetsQuery());
  return data ?? EMPTY;
}

export function useHeroName() {
  const assets = useAssets();
  const { t } = useTranslation('deadlock');
  return (heroId: number) =>
    assets.heroes[heroId]?.name ?? t('hero-unknown', { defaultValue: 'Hero {{id}}', id: heroId });
}

export function HeroIcon({ heroId, size = 'md' }: { heroId: number; size?: 'sm' | 'md' | 'lg' }) {
  const assets = useAssets();
  const hero = assets.heroes[heroId];
  const cls = size === 'md' ? 'dl-hero-icon' : `dl-hero-icon dl-hero-icon--${size}`;
  if (!hero?.small) return <span className={cls} aria-hidden="true" />;
  return <img className={cls} src={hero.small} alt={hero.name} title={hero.name} loading="lazy" decoding="async" />;
}

/** "Oracle 4" from a badge (tier * 10 + subrank), or null for an unranked badge. */
export function useRankName() {
  const assets = useAssets();
  return (badge: number | null | undefined): string | null => {
    if (!badge) return null;
    const tier = Math.floor(badge / 10);
    const sub = badge % 10;
    const name = assets.ranks.find((r) => r.tier === tier)?.name;
    if (!name) return null;
    return sub ? `${name} ${sub}` : name;
  };
}

export function RankBadge({ badge, size = 'md' }: { badge: number | null | undefined; size?: 'md' | 'lg' }) {
  const assets = useAssets();
  const rankName = useRankName();
  const { t } = useTranslation('deadlock');
  const name = rankName(badge);
  if (!badge || !name) {
    return <span className="dl-rank dl-muted">{t('rank-none', { defaultValue: 'Unranked' })}</span>;
  }
  const tier = assets.ranks.find((r) => r.tier === Math.floor(badge / 10));
  const src = tier?.images[badge % 10] ?? tier?.images[0] ?? null;
  return (
    <span className={size === 'lg' ? 'dl-rank dl-rank--lg' : 'dl-rank'}>
      {src && <img src={src} alt="" loading="lazy" decoding="async" />}
      <span>{name}</span>
    </span>
  );
}

/** A Steam profile picture, or the name's initial when there is none or it fails to load. */
export function Avatar({ src, name, size = 'md' }: { src: string | null; name: string; size?: 'sm' | 'md' | 'lg' }) {
  const cls = size === 'md' ? 'dl-avatar' : `dl-avatar dl-avatar--${size}`;
  const [failed, setFailed] = useState<string | null>(null);
  if (!src || failed === src) {
    return (
      <span className={`${cls} dl-avatar--blank`} aria-hidden="true">
        {name.slice(0, 1).toUpperCase()}
      </span>
    );
  }
  return <img className={cls} src={src} alt="" loading="lazy" decoding="async" onError={() => setFailed(src)} />;
}
