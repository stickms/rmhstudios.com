import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { PatchNoteItem } from '@/lib/arcade/updates';
import type { FollowState } from '@/lib/arcade/updates.contract';
import { capabilitiesFor } from '@/lib/game-capabilities';
import type { RatingAgg, ReviewView } from '@/lib/games/reviews';
import type { StoreTitle } from '@/lib/games/store-types';
import { AchievementIcon } from './AchievementIcon';
import { AlsoPlayedCard } from './AlsoPlayedCard';
import { FollowGameButton } from './FollowGameButton';
import { SteamUpdates } from './GameUpdates';
import { PlayingThisGame } from './PlayingThisGame';
import { SteamReviews } from './SteamReviews';
import { StoreCarousel } from './StoreCarousel';
import { Shelf, StoreFrame } from './StoreFrame';
import { StoreShots } from './StoreShots';
import { AboutTitle, Block, PlayBox, StoreTitleTop } from './StoreTitleTop';
import { WideCapsule } from './WideCapsule';

export type StoreTitleData = StoreTitle & {
  signedIn: boolean;
  /** Empty for an app: only games take reviews. */
  agg: RatingAgg;
  reviews: ReviewView[];
  /** The latest patch notes and the viewer's follow state; null for a title with no patch notes. */
  updates: { notes: PatchNoteItem[]; follow: FollowState } | null;
};

const SIMILAR_SIZES = '(max-width: 767px) 135vw, 490px';
/** How many achievement icons the block on the right shows; the library page has them all. */
const ACHIEVEMENTS_SHOWN = 4;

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
 */
export function StoreTitlePage({ data }: { data: StoreTitleData }) {
  const { t } = useTranslation('games-hub');
  const { card } = data;
  const isGame = card.kind === 'game';
  const similar = t('steam-more-like-this', { defaultValue: 'More like this' });
  return (
    <StoreFrame ownHeading>
      {/* Keyed by title: choosing another title from the shelf starts its screenshots and its review form afresh. */}
      <article className="stm-title" key={card.id}>
        <StoreTitleTop
          card={card}
          status={data.status}
          agg={data.agg}
          shots={data.shots.length > 0 ? <StoreShots shots={data.shots} title={card.title} /> : null}
        />

        <div className="stm-title-acts">
          {data.updates ? <FollowGameButton gameId={card.id} signedIn={data.signedIn} initial={data.updates.follow} /> : null}
          <Link to="/games/$gameId" params={{ gameId: card.id }} className="stm-btn">
            {t('steam-view-library', { defaultValue: 'View in your library' })}
          </Link>
        </div>

        <div className="stm-title-cols">
          <div className="stm-title-main">
            <PlayBox card={card} />
            <AboutTitle card={card} text={data.longDescription} />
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
            {isGame ? (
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
