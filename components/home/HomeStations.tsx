import { useMemo, useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowUpRight, Gamepad2, Newspaper, ShoppingBag, Users, type LucideIcon } from 'lucide-react';
import './home-orbit.css';

/**
 * Stations (Home, Orbit 2026-12-14, second cut): the four places that keep the studio turning (Games & Apps, News,
 * Communities, Store) as one row of compact cards right under the hero, so they are a tap away and the feed still
 * starts on the first screen of a phone (owner: "I want the feed to be more easily accessible without scrolling").
 * The first cut was a 420svh scroll-pinned section; its laptop now stands in the hero (HomeObject.tsx).
 *
 * Each card is ONE link: the place's planet (its glyph on a pastel orb with an orbit ring, owner 2026-12-14: "these
 * buttons need cooler designs"), its name, and its one sentence on a wide screen. Pointing at a
 * card (or giving its link focus) puts that station on the hero laptop's screen: the card sends `home:station` with its
 * index, and `null` when the pointer or focus leaves (HomeObject listens). On a phone the row scrolls sideways, card by
 * card, with a fade at the end that says there is more.
 */

export const STATION_EVENT = 'home:station';
export const STATION_COUNT = 4;

interface StationDef {
  id: 'games' | 'news' | 'communities' | 'store';
  href: '/games' | '/news' | '/communities' | '/store';
  Icon: LucideIcon;
}

const STATIONS: readonly StationDef[] = [
  { id: 'games', href: '/games', Icon: Gamepad2 },
  { id: 'news', href: '/news', Icon: Newspaper },
  { id: 'communities', href: '/communities', Icon: Users },
  { id: 'store', href: '/store', Icon: ShoppingBag },
];

/** The four stations' words, shared with the laptop's screen. */
export function useStationCopy() {
  const { t } = useTranslation('feed');
  return useMemo(
    () => [
      {
        title: t('home-st-games', { defaultValue: 'Games & Apps' }),
        body: t('home-st-games-body', {
          defaultValue: 'Party games, puzzles and stories you play in the browser, alone or with friends.',
        }),
        cta: t('home-st-games-cta', { defaultValue: 'Open Games & Apps' }),
      },
      {
        title: t('home-st-news', { defaultValue: 'News' }),
        body: t('home-st-news-body', { defaultValue: "The day's stories and the studio's own notes, in one place." }),
        cta: t('home-st-news-cta', { defaultValue: 'Open News' }),
      },
      {
        title: t('home-st-communities', { defaultValue: 'Communities' }),
        body: t('home-st-communities-body', {
          defaultValue: 'Groups around a game, a city or a craft, each with its own feed.',
        }),
        cta: t('home-st-communities-cta', { defaultValue: 'Open Communities' }),
      },
      {
        title: t('home-st-store', { defaultValue: 'Store' }),
        body: t('home-st-store-body', {
          defaultValue: 'Themes, frames and badges for your profile, bought with coins.',
        }),
        cta: t('home-st-store-cta', { defaultValue: 'Open Store' }),
      },
    ],
    [t],
  );
}

function announce(index: number | null) {
  window.dispatchEvent(new CustomEvent<number | null>(STATION_EVENT, { detail: index }));
}

export function HomeStations() {
  const { t } = useTranslation('feed');
  const id = useId();
  const copy = useStationCopy();
  // The card's own line, short enough to show whole (owner, 2026-12-14: the descriptions were cut off); the laptop's
  // screen keeps the full sentence.
  const short = [
    t('home-st-games-short', { defaultValue: 'Party games, puzzles and stories.' }),
    t('home-st-news-short', { defaultValue: "Today's stories and studio notes." }),
    t('home-st-communities-short', { defaultValue: 'Groups for games, cities and crafts.' }),
    t('home-st-store-short', { defaultValue: 'Themes, frames and badges.' }),
  ];
  return (
    <nav className="home-stations" aria-labelledby={`${id}-h`} data-slot="home-stations">
      <h2 id={`${id}-h`} className="sr-only">
        {t('home-st-title', { defaultValue: 'Stations' })}
      </h2>
      <ol className="home-stations__row">
        {STATIONS.map((s, i) => (
          <li key={s.id}>
            <Link
              to={s.href}
              className="home-st"
              data-station={s.id}
              data-home-spot
              onPointerEnter={(e) => e.pointerType === 'mouse' && announce(i)}
              onPointerLeave={(e) => e.pointerType === 'mouse' && announce(null)}
              onFocus={() => announce(i)}
              onBlur={() => announce(null)}
            >
              <span className="home-st__dots" aria-hidden />
              <span className="home-st__top">
                <span className="home-st__planet" aria-hidden>
                  <span className="home-st__ring" />
                  <span className="home-st__orb">
                    <s.Icon className="home-st__icon" />
                  </span>
                </span>
                <ArrowUpRight aria-hidden className="home-st__go flip" />
              </span>
              <span className="home-st__title">{copy[i].title}</span>
              <span className="home-st__body">{short[i]}</span>
            </Link>
          </li>
        ))}
      </ol>
    </nav>
  );
}
