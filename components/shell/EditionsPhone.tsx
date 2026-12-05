import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Gamepad2, Library, Music, Newspaper, Search } from 'lucide-react';

/**
 * A handset that stands in the gap beside the feed on a very wide window, turned at an angle, and turns as the page
 * scrolls (owner, 2026-12-05: "add the iphone as well … put it in the empty space along with the liquid globe"). It is
 * our own drawing in CSS, not a picture of a real phone: a dark frame, a speaker pill and a screen of RMH's own sections,
 * each a real link. editions.css shows it only from 1760px, where the column leaves the gap; elsewhere it is not
 * rendered (`display: none`), so it is never in the tab order on a narrow window.
 */
export function EditionsPhone() {
  const { t } = useTranslation('feed');
  const apps = [
    { to: '/games', label: t('phone-games', { defaultValue: 'Games' }), Icon: Gamepad2 },
    { to: '/rmhmusic', label: t('phone-music', { defaultValue: 'Music' }), Icon: Music },
    { to: '/library', label: t('phone-library', { defaultValue: 'Library' }), Icon: Library },
    { to: '/news', label: t('phone-news', { defaultValue: 'News' }), Icon: Newspaper },
  ] as const;
  return (
    <aside className="ed-phone" aria-label={t('phone-label', { defaultValue: 'RMH on your phone' })}>
      <div className="ed-phone__body">
        <div className="ed-phone__side" aria-hidden />
        <div className="ed-phone__screen">
          <span className="ed-phone__speaker" aria-hidden />
          <p className="ed-phone__brand">RMH Studios</p>
          <p className="ed-phone__lede">{t('phone-lede', { defaultValue: 'Play, listen and read in one place.' })}</p>
          <Link to="/explore" search={{ q: '', tab: 'top' }} className="ed-phone__ask">
            <Search className="size-3.5" aria-hidden />
            {t('phone-ask', { defaultValue: 'Ask RMH anything' })}
          </Link>
          <ul className="ed-phone__apps">
            {apps.map(({ to, label, Icon }) => (
              <li key={to}>
                <Link to={to} className="ed-phone__app">
                  <span className="ed-phone__icon" aria-hidden>
                    <Icon className="size-5" />
                  </span>
                  {label}
                </Link>
              </li>
            ))}
          </ul>
          <span className="ed-phone__home" aria-hidden />
        </div>
      </div>
    </aside>
  );
}
