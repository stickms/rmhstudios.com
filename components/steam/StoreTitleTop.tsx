import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { ChevronRight, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Skeleton } from '@/components/ui/skeleton';
import { getCuratedBuild } from '@/lib/builds/curated';
import { isOffSite } from '@/lib/games/library';
import { summaryLabel } from '@/lib/games/review-extras';
import type { RatingAgg } from '@/lib/games/reviews';
import type { StoreCard } from '@/lib/games/store-types';
import { DownloadButtons } from './DownloadButtons';
import { PlayLabel } from './GameHero';
import { useReviewLabels } from './review-labels';
import { WideArt } from './WideCapsule';

/*
 * The parts of a title's store page that the catalog alone can draw: its first screen, the Play box and "About". The
 * page and its pending view (`StoreTitlePending` in GamePagePending.tsx) both draw them, so nothing moves between the two.
 */

const CAPSULE_SIZES = '(max-width: 899px) 100vw, 560px';

type TopProps = {
  card: StoreCard;
  status: string | null;
  /** Null while the score is loading. */
  agg: RatingAgg | null;
  /** The screenshots, or what stands in for them; null for a title with none. */
  shots: ReactNode;
};

/** The trail over the title: the Store, the title's first tag, the title. */
function Trail({ title, tag }: { title: string; tag: string | undefined }) {
  const { t } = useTranslation('games-hub');
  return (
    <nav className="stm-trail" aria-label={t('steam-trail', { defaultValue: 'Breadcrumb' })}>
      <ol>
        <li>
          <Link to="/games/store">{t('steam-nav-store', { defaultValue: 'Store' })}</Link>
          <ChevronRight aria-hidden className="rtl-flip" />
        </li>
        {tag ? (
          <li>
            <Link to="/games/store" search={{ tag }}>
              {tag}
            </Link>
            <ChevronRight aria-hidden className="rtl-flip" />
          </li>
        ) : null}
        <li aria-current="page">{title}</li>
      </ol>
    </nav>
  );
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <dt>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/** What players think, in the words the reviews card uses; the numbers alone while there are too few to sum up. */
function ReviewSummary({ agg }: { agg: RatingAgg }) {
  const { t } = useTranslation('games-hub');
  const labels = useReviewLabels();
  if (agg.count === 0) {
    return <a href="#reviews">{t('steam-reviews-none', { defaultValue: 'No reviews yet' })}</a>;
  }
  const label = summaryLabel(agg.positive ?? 0, agg.count);
  return (
    <a href="#reviews">
      {label ? <span className="stm-verdict">{labels[label.key]} </span> : null}
      {t('steam-reviews-score', { defaultValue: '{{average}} of 5 ({{n}})', average: agg.average, n: agg.count })}
    </a>
  );
}

/** The right half of the first screen: the capsule, one line about the title, and its facts. */
function Glance({ card, status, agg }: Omit<TopProps, 'shots'>) {
  const { t } = useTranslation('games-hub');
  return (
    <div className="stm-glance">
      <WideArt build={card} sizes={CAPSULE_SIZES} />
      <p className="stm-glance-text" dir="auto">
        {card.description}
      </p>
      <dl className="stm-facts">
        {card.kind === 'game' ? (
          <Fact label={t('reviews', { defaultValue: 'Reviews' })}>
            {agg ? <ReviewSummary agg={agg} /> : <Skeleton className="h-[0.8em] w-24" />}
          </Fact>
        ) : null}
        <Fact label={t('steam-developer', { defaultValue: 'Developer' })}>RMH Studios</Fact>
        {status ? <Fact label={t('steam-status', { defaultValue: 'Status' })}>{status}</Fact> : null}
        {card.players > 0 ? (
          <Fact label={t('steam-players-lately', { defaultValue: 'Players, last two weeks' })}>{card.players}</Fact>
        ) : null}
      </dl>
      <h2 className="stm-glance-h">{t('steam-tags', { defaultValue: 'Tags' })}</h2>
      <ul className="stm-taglinks">
        {card.tags.map((tag) => (
          <li key={tag}>
            <Link to="/games/store" search={{ tag }}>
              {tag}
            </Link>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Steam's purchase box, for a title that costs nothing: its name, "Free" and the green button. */
export function PlayBox({ card }: { card: StoreCard }) {
  const { t } = useTranslation('games-hub');
  const offSite = isOffSite(card.href);
  const downloads = getCuratedBuild(card.id)?.downloads;
  return (
    <section className="stm-buy" aria-labelledby="stm-buy-h">
      <div>
        <h2 id="stm-buy-h">
          {card.kind === 'app'
            ? t('steam-buy-launch', { defaultValue: 'Launch {{title}}', title: card.title })
            : downloads
              ? t('steam-buy-download', { defaultValue: 'Download {{title}}', title: card.title })
              : t('steam-buy-play', { defaultValue: 'Play {{title}}', title: card.title })}
        </h2>
        {downloads ? (
          <p>{t('steam-buy-newest-free', { defaultValue: 'Free. You get the newest version, and it updates itself.' })}</p>
        ) : offSite ? (
          <p>{t('steam-buy-offsite', { defaultValue: 'Opens its own site in a new tab.' })}</p>
        ) : card.kind === 'game' ? (
          <p>{t('steam-buy-browser', { defaultValue: 'Runs in your browser. Nothing to install.' })}</p>
        ) : null}
      </div>
      {downloads ? (
        <DownloadButtons gameId={card.id} systems={downloads} />
      ) : (
        <div className="stm-buy-act">
          <span>{t('steam-free', { defaultValue: 'Free' })}</span>
          <a
            className="stm-btn stm-btn-play"
            href={card.href}
            {...(offSite ? { target: '_blank', rel: 'noopener noreferrer' } : {})}
          >
            <Play aria-hidden />
            <PlayLabel kind={card.kind} />
          </a>
        </div>
      )}
    </section>
  );
}

/** A block of the page's left column: small capitals on a hairline, as Steam heads "About this game". */
export function Block({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section className="stm-block" aria-labelledby={id}>
      <h2 id={id}>{title}</h2>
      {children}
    </section>
  );
}

/** What the title is, in the catalog's own words. */
export function AboutTitle({ card, text }: { card: StoreCard; text: string }) {
  const { t } = useTranslation('games-hub');
  return (
    <Block
      id="stm-about-title"
      title={
        card.kind === 'game'
          ? t('steam-about-game', { defaultValue: 'About this game' })
          : t('steam-about-app', { defaultValue: 'About this app' })
      }
    >
      <p dir="auto">{text}</p>
    </Block>
  );
}

/** The trail, the name, and the screenshots beside the facts. */
export function StoreTitleTop({ card, status, agg, shots }: TopProps) {
  const { t } = useTranslation('games-hub');
  return (
    <>
      <Trail title={card.title} tag={card.tags[0]} />
      <div className="stm-title-top">
        <h1>{card.title}</h1>
        <Link to="/games/hub/$gameId" params={{ gameId: card.id }} className="stm-btn">
          {t('steam-hub-heading', { defaultValue: 'Community Hub' })}
        </Link>
      </div>
      <div className="stm-stage" data-shots={shots ? 'true' : undefined}>
        {shots}
        <Glance card={card} status={status} agg={agg} />
      </div>
    </>
  );
}
