/**
 * The pages for when something is wrong, on the pages React draws: what happened, the nearest right place, and a way to
 * search. The same markup, sheet and places as the Rust pages' (`web-rs/crates/ui/src/ui/astray.rs`).
 *
 * Nothing of the address is written out. The nearest place is one of a fixed list, chosen by the address's first part
 * alone, so it says nothing about whether anything is there.
 */
import type { ReactNode } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { stripUrlLocale } from '@/lib/i18n/url-locale';
import places from '@/web-rs/crates/ui/places.json';
import '@/web-rs/crates/ui/sheets/astray.css';

/** The section an address is in, unless it is that section's own page. */
export function nearPlace(pathname: string) {
  const path = stripUrlLocale(pathname);
  const first = path.split('/')[1] ?? '';
  return places.find((place) => place.at.includes(first) && place.to !== path);
}

interface AstrayProps {
  mark: string;
  title: string;
  said: string;
  /** The one thing to do, when the page knows better than the nearest place. */
  action?: ReactNode;
  /** Said at once by a screen reader: a failure, not a page that was asked for. */
  alert?: boolean;
  children?: ReactNode;
}

/** Home is the one thing to do when there is nothing nearer. The search is a plain form, so it works when the app is
 *  what failed. */
export function Astray({ mark, title, said, action, alert, children }: AstrayProps) {
  const { t } = useTranslation('c-ui');
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const place = nearPlace(pathname);
  const placeName = place ? t(place.key, { defaultValue: place.name }) : '';
  const home = t('astray-home', { defaultValue: 'Home' });
  const search = t('astray-search', { defaultValue: 'Search the site' });
  return (
    <div
      role={alert ? 'alert' : undefined}
      className="error-page astray-page flex min-h-dvh w-full flex-col justify-center bg-site-bg px-5"
    >
      <span hidden data-shell-margin="off" data-shell-wide="" />
      <section className="astray">
        <nav className="astray-trail" aria-label={t('astray-trail', { defaultValue: 'Where this is' })}>
          <ol>
            <li>
              <Link className="astray-stop" to="/">
                {home}
              </Link>
            </li>
            {place ? (
              <li>
                <Link className="astray-stop" to={place.to as string}>
                  {placeName}
                </Link>
              </li>
            ) : null}
          </ol>
        </nav>
        <p className="astray-mark" aria-hidden="true">
          {mark}
        </p>
        <div className="astray-body">
          <h1 className="astray-title">{title}</h1>
          <p className="astray-said">{said}</p>
          {children}
          <div className="astray-ways">
            {action ??
              (place ? (
                <Button asChild variant="primary">
                  <Link to={place.to as string}>
                    {t('astray-go', { defaultValue: 'Go to {{place}}', place: placeName })}
                  </Link>
                </Button>
              ) : null)}
            <Button asChild variant={action || place ? 'default' : 'primary'}>
              <Link to="/">{home}</Link>
            </Button>
          </div>
          <form className="astray-search" role="search" action="/explore" method="get">
            <Input type="search" name="q" maxLength={200} aria-label={search} placeholder={search} />
            <Button type="submit" variant="default">
              {t('astray-search-button', { defaultValue: 'Search' })}
            </Button>
          </form>
        </div>
      </section>
    </div>
  );
}
