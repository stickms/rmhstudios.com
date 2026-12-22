import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { AlsoPlayed } from '@/lib/games/store-types';
import { TitleArt } from './TitleArt';

/** "Players also played": the titles this one's players spend time in. Nothing is drawn when there are none. */
export function AlsoPlayedCard({
  titles,
  to,
}: {
  titles: AlsoPlayed[];
  /** Where a title opens: its library page, or its store page. */
  to: '/games/$gameId' | '/games/store/$gameId';
}) {
  const { t } = useTranslation('games-hub');
  if (titles.length === 0) return null;
  return (
    <section className="stm-card" aria-labelledby="stm-also-h">
      <h2 id="stm-also-h" className="stm-card-head">
        {t('steam-also-played', { defaultValue: 'Players also played' })}
      </h2>
      <ul className="stm-people">
        {titles.map((a) => (
          <li key={a.id}>
            <Link to={to} params={{ gameId: a.id }} className="stm-person">
              <TitleArt
                build={{ title: a.title, thumbnailUrl: a.thumbnailUrl, hue: a.hue }}
                width={32}
                height={32}
                className="stm-art-sm"
              />
              <span className="stm-person-name">{a.title}</span>
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}
