import type { ReactNode } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { ChevronRight, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Skeleton } from '@/components/ui/skeleton';
import type { PatchNoteItem } from '@/lib/arcade/updates';
import type { FollowState } from '@/lib/arcade/updates.contract';
import { getCuratedBuild } from '@/lib/builds/curated';
import { capabilitiesFor } from '@/lib/game-capabilities';
import { isOffSite } from '@/lib/games/library';
import { summaryLabel } from '@/lib/games/review-extras';
import type { RatingAgg, ReviewView } from '@/lib/games/reviews';
import { storeStatus } from '@/lib/games/store';
import type { StoreTitle } from '@/lib/games/store-types';
import { AchievementIcon } from './AchievementIcon';
import { AlsoPlayedCard } from './AlsoPlayedCard';
import { FollowGameButton } from './FollowGameButton';
import { PlayLabel } from './GameHero';
import { SteamUpdates } from './GameUpdates';
import { PlayingThisGame } from './PlayingThisGame';
import { useReviewLabels } from './review-labels';
import { SteamReviews } from './SteamReviews';
import { StoreCarousel } from './StoreCarousel';
import { Shelf, StoreFrame } from './StoreFrame';
import { StoreShots } from './StoreShots';
import { WideArt, WideCapsule } from './WideCapsule';

export type StoreTitleData = StoreTitle & {
  signedIn: boolean;
  /** Empty for an app: only games take reviews. */
  agg: RatingAgg;
  reviews: ReviewView[];
  /** The latest patch notes and the viewer's follow state; null for a title with no patch notes. */
  updates: { notes: PatchNoteItem[]; follow: FollowState } | null;
};

const CAPSULE_SIZES = '(max-width: 899px) 100vw, 560px';
const SIMILAR_SIZES = '(max-width: 767px) 135vw, 490px';
/** How many achievement icons the block on the right shows; the library page has them all. */
const ACHIEVEMENTS_SHOWN = 4;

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
function Glance({ data, pending }: { data: StoreTitleData; pending: boolean }) {
  const { t } = useTranslation('games-hub');
  const { card } = data;
  return (
    <div className="stm-glance">
      <WideArt build={card} sizes={CAPSULE_SIZES} />
      <p className="stm-glance-text" dir="auto">{card.description}</p>
      <dl className="stm-facts">
        {card.kind === 'game' ? (
          <Fact label={t('reviews', { defaultValue: 'Reviews' })}>
            {pending ? <Skeleton className="h-[0.8em] w-24" /> : <ReviewSummary agg={data.agg} />}
          </Fact>
        ) : null}
        <Fact label={t('steam-developer', { defaultValue: 'Developer' })}>RMH Studios</Fact>
        {data.status ? <Fact label={t('steam-status', { defaultValue: 'Status' })}>{data.status}</Fact> : null}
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
function PlayBox({ data }: { data: StoreTitleData }) {
  const { t } = useTranslation('games-hub');
  const { card } = data;
  const offSite = isOffSite(card.href);
  return (
    <section className="stm-buy" aria-labelledby="stm-buy-h">
      <div>
        <h2 id="stm-buy-h">
          {card.kind === 'app'
            ? t('steam-buy-launch', { defaultValue: 'Launch {{title}}', title: card.title })
            : t('steam-buy-play', { defaultValue: 'Play {{title}}', title: card.title })}
        </h2>
        {offSite ? (
          <p>{t('steam-buy-offsite', { defaultValue: 'Opens its own site in a new tab.' })}</p>
        ) : card.kind === 'game' ? (
          <p>{t('steam-buy-browser', { defaultValue: 'Runs in your browser. Nothing to install.' })}</p>
        ) : null}
      </div>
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
    </section>
  );
}

/** A block of the page's left column: small capitals on a hairline, as Steam heads "About this game". */
function Block({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section className="stm-block" aria-labelledby={id}>
      <h2 id={id}>{title}</h2>
      {children}
    </section>
  );
}

function Achievements({ data }: { data: StoreTitleData }) {
  const { t } = useTranslation('games-hub');
  const all = data.achievements;
  if (all.length === 0) return null;
  return (
    <section className="stm-card" aria-labelledby="stm-store-ach">
      <h2 id="stm-store-ach" className="stm-card-head">
        {t('steam-achievements', { defaultValue: 'Achievements' })}
        <span className="stm-count">{all.length}</span>
      </h2>
      <ul className="stm-store-ach">
        {all.slice(0, ACHIEVEMENTS_SHOWN).map((a) => (
          <li key={a.id}>
            <AchievementIcon id={a.id} tier={a.tier} unlocked target={a.target} size={48} />
            <span>{a.name}</span>
          </li>
        ))}
      </ul>
      <div className="stm-card-note">
        <Link to="/games/$gameId" params={{ gameId: data.card.id }} hash="achievements" className="stm-btn">
          {t('steam-ach-all', { defaultValue: 'View all achievements' })}
        </Link>
      </div>
    </section>
  );
}

/** Where else the title lives: its Community Hub, its patch notes and its guides. */
function Links({ data }: { data: StoreTitleData }) {
  const { t } = useTranslation('games-hub');
  const params = { gameId: data.card.id };
  return (
    <section className="stm-card" aria-labelledby="stm-store-links">
      <h2 id="stm-store-links" className="stm-card-head">
        {t('steam-links', { defaultValue: 'Links' })}
      </h2>
      <ul className="stm-links">
        <li>
          <Link to="/games/hub/$gameId" params={params}>
            {t('steam-hub-heading', { defaultValue: 'Community Hub' })}
          </Link>
        </li>
        {data.card.kind === 'game' ? (
          <li>
            <Link to="/games/$gameId" params={params} hash="guides">
              {t('guides', { defaultValue: 'Player guides' })}
            </Link>
          </li>
        ) : null}
        {data.updates ? (
          <li>
            <Link to="/games/$gameId/updates" params={params}>
              {t('steam-update-history', { defaultValue: 'Update history' })}
            </Link>
          </li>
        ) : null}
      </ul>
    </section>
  );
}

/**
 * One title's store page, laid out as Steam lays out an app's: the trail and the name, screenshots beside the facts,
 * the box with the Play button, then what it is, what the developers say, its features, patch notes and reviews, with
 * how it plays, its achievements and its links in a column at the side.
 *
 * `pending` draws the same page while its data loads: everything the catalog knows is real, and what it does not know
 * waits (the screenshots and the review score) or is left out until it is here.
 */
export function StoreTitlePage({ data, pending = false }: { data: StoreTitleData; pending?: boolean }) {
  const { t } = useTranslation('games-hub');
  const { card } = data;
  const isGame = card.kind === 'game';
  const similar = t('steam-more-like-this', { defaultValue: 'More like this' });
  return (
    <StoreFrame ownHeading pending={pending}>
      {/* Keyed by title: choosing another title from the shelf starts its screenshots and its review form afresh. */}
      <article className="stm-title" key={card.id}>
        <Trail title={card.title} tag={card.tags[0]} />
        <div className="stm-title-top">
          <h1>{card.title}</h1>
          <Link to="/games/hub/$gameId" params={{ gameId: card.id }} className="stm-btn">
            {t('steam-hub-heading', { defaultValue: 'Community Hub' })}
          </Link>
        </div>

        <div className="stm-stage" data-shots={pending || data.shots.length > 0 ? 'true' : undefined}>
          {pending ? (
            <div className="stm-shots" aria-hidden>
              <Skeleton className="stm-shot-main" />
              <div className="stm-shot-strip" />
            </div>
          ) : (
            <StoreShots shots={data.shots} title={card.title} />
          )}
          <Glance data={data} pending={pending} />
        </div>

        <div className="stm-title-acts">
          {data.updates ? <FollowGameButton gameId={card.id} signedIn={data.signedIn} initial={data.updates.follow} /> : null}
          <Link to="/games/$gameId" params={{ gameId: card.id }} className="stm-btn">
            {t('steam-view-library', { defaultValue: 'View in your library' })}
          </Link>
        </div>

        <div className="stm-title-cols">
          <div className="stm-title-main">
            <PlayBox data={data} />
            <Block
              id="stm-about-title"
              title={
                isGame
                  ? t('steam-about-game', { defaultValue: 'About this game' })
                  : t('steam-about-app', { defaultValue: 'About this app' })
              }
            >
              <p dir="auto">{data.longDescription}</p>
            </Block>
            {data.copy ? (
              <>
                <Block id="stm-title-features" title={t('steam-key-features', { defaultValue: 'Key features' })}>
                  <ul className="stm-features" dir="auto">
                    {data.copy.features.map((f) => (
                      <li key={f}>{f}</li>
                    ))}
                  </ul>
                </Block>
                <Block id="stm-title-note" title={t('steam-from-developers', { defaultValue: 'From the developers' })}>
                  <p dir="auto">{data.copy.note}</p>
                </Block>
              </>
            ) : null}
            {data.updates && data.updates.notes.length > 0 ? (
              <SteamUpdates gameId={card.id} notes={data.updates.notes} />
            ) : null}
            {isGame && !pending ? (
              <SteamReviews
                gameId={card.id}
                signedIn={data.signedIn}
                initialReviews={data.reviews}
                initialAgg={data.agg}
              />
            ) : null}
          </div>
          <aside className="stm-title-side" aria-label={t('steam-title-side', { defaultValue: 'Details' })}>
            {isGame ? <PlayingThisGame gameId={card.id} caps={capabilitiesFor(card.id)} /> : null}
            <Achievements data={data} />
            <Links data={data} />
            <AlsoPlayedCard titles={data.alsoPlayed} to="/games/store/$gameId" />
          </aside>
        </div>
      </article>

      {data.similar.length > 0 ? (
        <Shelf id="stm-store-similar" title={similar}>
          <StoreCarousel key={card.id} label={similar} per={4}>
            {data.similar.map((c) => (
              <WideCapsule key={c.id} card={c} sizes={SIMILAR_SIZES} />
            ))}
          </StoreCarousel>
        </Shelf>
      ) : null}
    </StoreFrame>
  );
}

/** `/games/store/$gameId` while its loader runs: the same page from the catalog's entry. */
export function StoreTitlePending() {
  const { t } = useTranslation('games-hub');
  const { gameId } = useParams({ strict: false }) as { gameId?: string };
  const build = gameId ? getCuratedBuild(gameId) : undefined;
  const status = (
    <span role="status" className="stm-sr">
      {t('steam-store-loading', { defaultValue: 'Loading the Store…' })}
    </span>
  );
  if (!build) return <StoreFrame pending>{status}</StoreFrame>;
  return (
    <>
      {status}
      <StoreTitlePage
        pending
        data={{
          card: { ...build, logoUrl: build.logoUrl ?? null, players: 0, rating: null },
          longDescription: build.longDescription || build.description,
          status: storeStatus(build.status),
          shots: [],
          copy: null,
          achievements: [],
          similar: [],
          alsoPlayed: [],
          signedIn: false,
          agg: { average: 0, count: 0 },
          reviews: [],
          updates: null,
        }}
      />
    </>
  );
}
