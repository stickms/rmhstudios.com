import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AppWindow, ArrowUpRight, Gamepad2, Megaphone, ScrollText, type LucideIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { HomeUpdate, HomeUpdateKind } from '@/lib/home-updates';
import './home-orbit.css';
import './home-updates.css';

/**
 * "What's new" (Home, owner 2026-12-15: "dont have a 'game-release' hero instead we'll add a new announcements-type
 * card for that (make sure it auto updates with website changes and patch notes, game/app releases, etc"). One card
 * under the title: the live announcement pinned first, then the newest patch notes, new games and new apps.
 * Nothing here is written by hand: deploy.sh writes a patch note for each merged pull request (with DeepSeek, once per
 * commit) and records the games and apps it added; the items come from lib/home-updates.server.ts with Home's loader,
 * so the card is in the server HTML and never lands later to push the feed down. Design notes and references:
 * home-updates.css.
 *
 * Each item is ONE link, named by its title and described by its kind, date and line, so a screen reader hears the
 * title first and the rest after. The kind is always a word beside its icon and tint, never the tint alone.
 */
const KIND_ICON: Record<HomeUpdateKind, LucideIcon> = {
  patch: ScrollText,
  game: Gamepad2,
  app: AppWindow,
  announcement: Megaphone,
};

/** A same-origin href as TanStack's `to` and `hash`. */
function splitHref(href: string): { to: string; hash?: string } {
  const at = href.indexOf('#');
  return at < 0 ? { to: href } : { to: href.slice(0, at), hash: href.slice(at + 1) };
}

export function HomeUpdatesCard({ items }: { items: readonly HomeUpdate[] }) {
  const { t } = useTranslation('feed');
  const id = useId();
  const kindLabel: Record<HomeUpdateKind, string> = {
    patch: t('home-up-kind-patch', { defaultValue: 'Patch notes' }),
    game: t('home-up-kind-game', { defaultValue: 'New game' }),
    app: t('home-up-kind-app', { defaultValue: 'New app' }),
    announcement: t('home-up-kind-announcement', { defaultValue: 'Announcement' }),
  };
  if (items.length === 0) return null;
  return (
    <section className="home-updates" aria-labelledby={`${id}-h`} data-slot="home-updates">
      <div className="home-updates__head">
        <h2 id={`${id}-h`} className="home-updates__title">
          {t('home-up-title', { defaultValue: "What's new" })}
        </h2>
        <Button asChild variant="ghost" size="sm" className="home-updates__all">
          <Link to="/site-history" hash="changes">
            {t('home-up-all', { defaultValue: 'All updates' })}
          </Link>
        </Button>
      </div>
      <ol className="home-updates__list">
        {items.map((item, i) => (
          <li key={item.id}>
            <UpdateRow item={item} kindLabel={kindLabel[item.kind]} idBase={`${id}-${i}`} />
          </li>
        ))}
      </ol>
    </section>
  );
}

function UpdateRow({ item, kindLabel, idBase }: { item: HomeUpdate; kindLabel: string; idBase: string }) {
  const fmt = useLocaleFormat();
  const Icon = KIND_ICON[item.kind];
  const { to, hash } = splitHref(item.href);
  // UTC, so the server and the browser print the same day and hydration matches.
  const day = fmt.date(item.date, { month: 'short', day: 'numeric', timeZone: 'UTC' });
  return (
    <Link
      to={to}
      hash={hash}
      className="home-up"
      data-kind={item.kind}
      aria-labelledby={`${idBase}-t`}
      aria-describedby={`${idBase}-m ${idBase}-d`}
    >
      <span className="home-up__mark" aria-hidden>
        {item.iconPath ? (
          <img src={item.iconPath} alt="" width={36} height={36} loading="lazy" decoding="async" />
        ) : (
          <Icon className="home-up__icon" />
        )}
      </span>
      <div className="home-up__main">
        <span id={`${idBase}-m`} className="home-up__meta">
          <span className="home-up__kind">{kindLabel}</span>
          <span aria-hidden className="home-up__sep">
            ·
          </span>
          <time dateTime={item.date}>{day}</time>
        </span>
        <span id={`${idBase}-t`} className="home-up__title" dir="auto">
          {item.title}
        </span>
        <div id={`${idBase}-d`} className="home-up__detail">
          {item.bullets.length > 0 ? (
            <ul className="home-up__bullets">
              {item.bullets.map((b) => (
                // The row runs the page's way, so its bullet stands on the page's side; the words run their own.
                <li key={b}>
                  <span dir="auto">{b}</span>
                </li>
              ))}
            </ul>
          ) : item.line ? (
            <span className="home-up__line" dir="auto">
              {item.line}
            </span>
          ) : null}
        </div>
      </div>
      <ArrowUpRight aria-hidden className="home-up__go flip" />
    </Link>
  );
}
