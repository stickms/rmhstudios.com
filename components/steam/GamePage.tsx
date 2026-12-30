import { Link } from '@tanstack/react-router';
import { ArrowLeft, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { GameTracker } from '@/components/arcade/GameTracker';
import { HowToPlay } from '@/components/games/HowToPlay';
import { NightrailTrickBoard } from '@/components/games/NightrailTrickBoard';
import { getCuratedBuild } from '@/lib/builds/curated';
import type { LibraryExtras } from '@/lib/games/detail-types';
import { formatLastPlayed, formatPlaytime } from '@/lib/games/format-playtime';
import { isOffSite } from '@/lib/games/library';
import type { GuideSummary, RatingAgg, ReviewView } from '@/lib/games/reviews';
import type { TrickView } from '@/lib/trick-week/trick-week';
import { DownloadButtons } from './DownloadButtons';
import { GameHero, PlayLabel } from './GameHero';
import { SteamAchievements } from './SteamAchievements';
import { CollectionMenu } from './CollectionMenu';
import { SteamCards } from './SteamCards';
import type { AlsoPlayed } from '@/lib/games/store-types';
import { SteamGuides } from './SteamGuides';
import { FollowGameButton } from './FollowGameButton';
import { SteamUpdates, UpdatesLabel } from './GameUpdates';
import type { PatchNoteItem } from '@/lib/arcade/updates';
import type { FollowState } from '@/lib/arcade/updates.contract';
import { SteamCommunity, SteamFriends } from './SteamPeople';
import { SteamReviews } from './SteamReviews';
import { ReplayBoard } from '@/components/replays/ReplayBoard';
import type { BoardReplay } from '@/lib/game/replay-library';
import { AlsoPlayedCard } from './AlsoPlayedCard';
import { PersonalBests, type PersonalBestsData } from './PersonalBests';

export type { PersonalBestsData };
import { PlayingThisGame } from './PlayingThisGame';
import { capabilitiesFor } from '@/lib/game-capabilities';
import { scoredGameIds } from '@/lib/game/registry';
import { gameDescription } from './game-descriptions';

export type GamePageData = {
  gameId: string;
  kind: 'game' | 'app';
  title: string;
  description: string;
  tags: string[];
  playHref: string;
  image: string | null;
  bannerUrl: string | null;
  logoUrl: string | null;
  hue: number;
  agg: RatingAgg;
  reviews: ReviewView[];
  guides: GuideSummary[];
  signedIn: boolean;
  aiEnabled: boolean;
  trickOfTheWeek: TrickView | null;
  extras: LibraryExtras;
  alsoPlayed: AlsoPlayed[];
  updates: { notes: PatchNoteItem[]; follow: FollowState } | null;
  /** Top public replays; null when the title records none. */
  replays: BoardReplay[] | null;
  /** The viewer's record history (scored games, signed in); null when it does not apply or could not be read. */
  personalBests: PersonalBestsData | null;
};

/**
 * One title's page, the way Steam's Library draws a game: the hero art with the title,
 * a bar with the green Play button and your numbers (play time, last played,
 * achievements), the hub's links, then two columns — achievements, reviews and guides
 * on the left; friends, community and the blurb on the right. Apps have no reviews or
 * guides. Off-site titles show only the hero and Play (they cannot accrue playtime), and a game to download has a button
 * for each system in Play's place.
 */
export function GamePage({ data }: { data: GamePageData }) {
  const { t } = useTranslation('games-hub');
  const { extras } = data;
  const isGame = data.kind === 'game';
  // An unlisted title has a library page but none in the Store.
  const build = getCuratedBuild(data.gameId);
  const inStore = !!build;
  const downloads = build?.downloads;
  const offSite = isOffSite(data.playHref);
  // What is not played on this site has no play time, no achievements and nobody seen playing it.
  const away = offSite || !!downloads;
  const done = extras.achievements.filter((a) => a.unlocked).length;
  const total = extras.achievements.length;
  const last = formatLastPlayed(extras.activity?.lastPlayedAt ?? null);
  const lastLabel =
    last.key === 'never'
      ? t('steam-never', { defaultValue: 'Never' })
      : last.key === 'today'
        ? t('steam-today', { defaultValue: 'Today' })
        : last.key === 'yesterday'
          ? t('steam-yesterday', { defaultValue: 'Yesterday' })
          : t('steam-days-ago', { count: Number(last.days), defaultValue_one: '{{n}} day ago', defaultValue: '{{n}} days ago', n: last.days });

  return (
    <article className="stm-hub">
      <Link to="/games" className="stm-back stm-back-phone">
        <ArrowLeft aria-hidden />
        {t('steam-back-library', { defaultValue: 'Library' })}
      </Link>

      <GameHero
        title={data.title}
        image={data.image}
        bannerUrl={data.bannerUrl}
        logoUrl={data.logoUrl}
        hue={data.hue}
      />

      <div className="stm-actionbar">
        {downloads ? (
          <DownloadButtons gameId={data.gameId} systems={downloads} />
        ) : (
          <a
            className="stm-btn stm-btn-play"
            href={data.playHref}
            {...(offSite ? { target: '_blank', rel: 'noopener noreferrer' } : {})}
          >
            <Play aria-hidden />
            <PlayLabel kind={data.kind} />
          </a>
        )}
        <CollectionMenu gameId={data.gameId} />
        {data.updates ? (
          <FollowGameButton gameId={data.gameId} signedIn={data.signedIn} initial={data.updates.follow} />
        ) : null}
        {away ? null : (
          <dl className="stm-stats">
            {data.signedIn ? (
              <>
                <div>
                  <dt>{data.kind === 'app' ? t('steam-time-used', { defaultValue: 'Time used' }) : t('steam-play-time', { defaultValue: 'Play time' })}</dt>
                  <dd>{formatPlaytime(extras.activity?.totalSeconds ?? 0)}</dd>
                </div>
                <div>
                  <dt>{t('steam-last-played', { defaultValue: 'Last played' })}</dt>
                  <dd>{lastLabel}</dd>
                </div>
                {total > 0 ? (
                  <div>
                    <dt>{t('steam-achievements', { defaultValue: 'Achievements' })}</dt>
                    <dd>
                      {done} / {total}
                    </dd>
                  </div>
                ) : null}
              </>
            ) : (
              <div>
                <dt>{data.kind === 'app' ? t('steam-time-used', { defaultValue: 'Time used' }) : t('steam-play-time', { defaultValue: 'Play time' })}</dt>
                <dd className="stm-stat-note">
                  {t('steam-signin-track', { defaultValue: 'Sign in to track your time and progress.' })}
                </dd>
              </div>
            )}
            {isGame && data.agg.count > 0 ? (
              <div>
                <dt>{t('rating', { defaultValue: 'Rating' })}</dt>
                <dd>
                  {data.agg.average} <span className="stm-muted">({data.agg.count})</span>
                </dd>
              </div>
            ) : null}
          </dl>
        )}
      </div>

      <nav className="stm-hubnav" aria-label={t('steam-hub-nav', { defaultValue: 'On this page' })}>
        {total > 0 ? <a href="#achievements">{t('steam-achievements', { defaultValue: 'Achievements' })}</a> : null}
        {extras.cards ? <a href="#cards">{t('steam-trading-cards', { defaultValue: 'Trading Cards' })}</a> : null}
        {away ? null : <a href="#friends">{t('steam-friends-short', { defaultValue: 'Friends' })}</a>}
        {data.updates ? <a href="#updates"><UpdatesLabel /></a> : null}
        {isGame ? <a href="#reviews">{t('reviews', { defaultValue: 'Reviews' })}</a> : null}
        {isGame ? <a href="#guides">{t('guides', { defaultValue: 'Player guides' })}</a> : null}
        <Link to="/games/hub/$gameId" params={{ gameId: data.gameId }}>
          {t('steam-hub-heading', { defaultValue: 'Community Hub' })}
        </Link>
        {inStore ? (
          <Link to="/games/store/$gameId" params={{ gameId: data.gameId }}>
            {t('steam-store-page', { defaultValue: 'Store page' })}
          </Link>
        ) : null}
        <a href="#community">{t('steam-community', { defaultValue: 'Community' })}</a>
      </nav>

      <div className="stm-hub-cols">
        <div className="stm-hub-main">
          {away ? null : <SteamAchievements items={extras.achievements} signedIn={data.signedIn} />}
          {extras.cards ? (
            <SteamCards gameId={data.gameId} title={data.title} hue={data.hue} cards={extras.cards} />
          ) : null}
          {/* Drawn only when there are records to show: the server read them with the page. When that read failed, the
              card asks for itself. */}
          {isGame && data.signedIn && scoredGameIds().includes(data.gameId) ? (
            data.personalBests ? (
              data.personalBests.rows.length > 0 ? (
                <PersonalBests gameId={data.gameId} initial={data.personalBests} />
              ) : null
            ) : (
              <PersonalBests gameId={data.gameId} />
            )
          ) : null}
          {data.gameId === 'nightrail' ? (
            <div className="stm-legacy">
              <NightrailTrickBoard winner={data.trickOfTheWeek ?? null} signedIn={data.signedIn} />
            </div>
          ) : null}
          {data.updates ? <SteamUpdates gameId={data.gameId} notes={data.updates.notes} /> : null}
          {isGame ? (
            <>
              <div className="stm-legacy">
                <GameTracker gameId={data.gameId} signedIn={data.signedIn} />
              </div>
              <SteamReviews
                gameId={data.gameId}
                signedIn={data.signedIn}
                initialReviews={data.reviews}
                initialAgg={data.agg}
              />
              <SteamGuides gameId={data.gameId} guides={data.guides} signedIn={data.signedIn} />
              {data.replays ? <ReplayBoard gameId={data.gameId} initial={data.replays} /> : null}
              {data.aiEnabled ? (
                <div className="stm-legacy">
                  <HowToPlay gameId={data.gameId} />
                </div>
              ) : null}
            </>
          ) : null}
        </div>

        <aside className="stm-hub-side">
          <section className="stm-card" aria-labelledby="stm-about-h">
            <h2 id="stm-about-h" className="stm-card-head">
              {t('steam-about', { defaultValue: 'About' })}
            </h2>
            <p className="stm-about">{gameDescription(t, data.gameId) ?? data.description}</p>
            <ul className="stm-tags" aria-label={t('steam-tags', { defaultValue: 'Tags' })}>
              {data.tags.map((tag) => (
                <li key={tag}>{tag}</li>
              ))}
            </ul>
          </section>
          {isGame ? <PlayingThisGame gameId={data.gameId} caps={capabilitiesFor(data.gameId)} /> : null}
          <AlsoPlayedCard titles={data.alsoPlayed} to="/games/$gameId" />
          {away ? null : <SteamFriends friends={extras.friends} signedIn={data.signedIn} kind={data.kind} />}
          <SteamCommunity communities={extras.communities} topPlayers={away ? [] : extras.topPlayers} />
        </aside>
      </div>
    </article>
  );
}
