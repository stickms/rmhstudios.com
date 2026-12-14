import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowRight } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { releaseGenre } from '@/components/feed/FeedRelease';
import type { FeedItem } from '@/lib/feed-types';
import './home-orbit.css';

/**
 * Featured games (Orbit): the studio's games and apps from the first page of the feed, as cards in one row that scrolls
 * sideways (snapping card by card). Each card is ONE link: the 2:3 cover, the title and the genre. The cover takes the
 * pointer's light and leans toward it (at most 4 degrees, `use-spotlight.ts`); the words under it never tilt.
 *
 * No filter chips: the row is what the studio put out last, not a catalogue (the catalogue is "All games").
 */
export function HomeGames({ items }: { items: readonly FeedItem[] }) {
  const { t } = useTranslation('feed');
  const id = useId();
  if (items.length === 0) return null;
  return (
    <section className="home-block" aria-labelledby={`${id}-h`} data-slot="home-games">
      <div className="home-block__head">
        <h2 id={`${id}-h`} className="home-h2">
          {t('home-games-title', { defaultValue: 'Featured games' })}
        </h2>
        <Button asChild variant="ghost" className="home-btn--ghost home-more">
          <Link to="/games">
            {t('home-games-all', { defaultValue: 'All games and apps' })}
            <ArrowRight aria-hidden className="flip" />
          </Link>
        </Button>
      </div>
      <ul className="home-games" aria-labelledby={`${id}-h`}>
        {items.map((item, i) => (
          <li key={item.id}>
            <GameCard item={item} labelledBy={`${id}-${i}`} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function GameCard({ item, labelledBy }: { item: FeedItem; labelledBy: string }) {
  const { t } = useTranslation('feed');
  const href = item.href ?? '/games';
  const body = (
    <>
      <span className="home-game__art" data-home-tilt>
        <OptimizedImage src={item.imagePath!} alt="" width={320} sizes="(max-width: 640px) 42vw, 190px" />
      </span>
      <span className="home-game__meta">
        <span id={labelledBy} className="home-game__title">
          <bdi>{item.title}</bdi>
        </span>
        <span className="home-game__genre">{releaseGenre(t, item)}</span>
      </span>
    </>
  );
  if (href.startsWith('http')) {
    return (
      <a href={href} className="home-game" data-home-spot target="_blank" rel="noopener noreferrer" aria-labelledby={labelledBy}>
        {body}
      </a>
    );
  }
  return (
    <Link to={href} className="home-game" data-home-spot aria-labelledby={labelledBy}>
      {body}
    </Link>
  );
}
