import { Link } from '@tanstack/react-router';
import { Star } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import type { StoreCard } from '@/lib/games/store-types';
import { cn } from '@/lib/utils';
import { TitleArt } from './TitleArt';

/**
 * A title's wide capsule art: the banner cropped to the box with its wordmark on top, which is how Steam's own wide
 * capsules read. A title with no banner shows its portrait card cropped, and one with no art a flat tile. Decorative:
 * the title is always written out in the link around it.
 */
export function WideArt({
  build,
  sizes,
  className,
}: {
  build: Pick<StoreCard, 'title' | 'thumbnailUrl' | 'bannerUrl' | 'logoUrl' | 'hue'>;
  /** The banner's drawn width, not the box's: a 3:1 banner that fills a 16:9 box is about 1.7 times as wide as it. */
  sizes: string;
  className?: string;
}) {
  return (
    <span className={cn('stm-wide', className)} aria-hidden>
      {build.bannerUrl ? (
        <>
          <OptimizedImage
            src={build.bannerUrl}
            alt=""
            width={640}
            height={213}
            sizes={sizes}
            className="stm-wide-img"
            suppressHydrationWarning
          />
          {build.logoUrl ? (
            <img
              className="stm-wide-logo"
              src={build.logoUrl}
              alt=""
              loading="lazy"
              decoding="async"
              suppressHydrationWarning
            />
          ) : null}
        </>
      ) : (
        <TitleArt build={build} width={480} height={270} className="stm-wide-img" />
      )}
    </span>
  );
}

/** The black chip at the foot of a store capsule: Steam puts the discount and the price here; ours is free to play. */
export function CapsuleChip({ card }: { card: Pick<StoreCard, 'rating'> }) {
  const { t } = useTranslation('games-hub');
  return (
    <span className="stm-chip">
      {card.rating ? (
        <span className="stm-chip-rating">
          <Star aria-hidden />
          <span className="stm-sr">{t('rating', { defaultValue: 'Rating' })}</span>
          {card.rating.average.toFixed(1)}
        </span>
      ) : null}
      <span className="stm-chip-price">{t('steam-free', { defaultValue: 'Free' })}</span>
    </span>
  );
}

/** One wide capsule in a store shelf: the art, the chip under it at the end, and the name for anyone who needs it read. */
export function WideCapsule({ card, sizes }: { card: StoreCard; sizes: string }) {
  return (
    <Link to="/games/store/$gameId" params={{ gameId: card.id }} className="stm-widecap">
      <WideArt build={card} sizes={sizes} />
      <span className="stm-widecap-foot">
        <span className="stm-widecap-name">{card.title}</span>
        <CapsuleChip card={card} />
      </span>
    </Link>
  );
}
