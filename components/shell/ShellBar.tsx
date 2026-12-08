import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Inbox, Search } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { ShellAccount } from './ShellAccount';
import { useInboxCount } from './use-inbox-count';

/**
 * The phone's bar (Meniscus; < 1024px only, site-shell.css): the studio's mark and name, then search, the inbox with
 * its unread count, and the account. 56px, in the page's flow at its top, so it scrolls away with the page and nothing
 * is fixed along the top edge (iOS edge contract). It has no band of its own: it stands on the ground. On desktop the
 * stem carries the brand and the margin the search and the account, so the bar is not displayed.
 */
export function ShellBar() {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const inbox = useInboxCount(Boolean(session));
  const searchLabel = t('shell-search', { defaultValue: 'Search' });
  const inboxLabel = t('shell-section-inbox', { defaultValue: 'Inbox' });
  return (
    <header className="lq-bar">
      <Link to="/" className="lq-brand" aria-label={t('shell-home-aria', { defaultValue: 'RMH Studios front page' })}>
        <span className="lq-mark" aria-hidden />
        {t('shell-brand', { defaultValue: 'RMH Studios' })}
      </Link>
      <Link
        to="/explore"
        search={{ q: '', tab: 'top' }}
        className="lq-act"
        aria-label={searchLabel}
        title={searchLabel}
      >
        <Search aria-hidden />
      </Link>
      {session && (
        // Named by its content, not `aria-label` (which would replace it): "Inbox", then the badge's "3 unread".
        <Link to="/messages" className="lq-act lq-bar__inbox" title={inboxLabel}>
          <Inbox aria-hidden />
          <span className="sr-only">{inboxLabel}</span>
          {inbox > 0 && (
            <span className="lq-badge">
              <span aria-hidden>{inbox > 99 ? '99+' : inbox}</span>
              <span className="sr-only">
                {t('shell-unread-count', {
                  count: inbox,
                  defaultValue_one: '{{count}} unread',
                  defaultValue_other: '{{count}} unread',
                })}
              </span>
            </span>
          )}
        </Link>
      )}
      <ShellAccount size={32} />
    </header>
  );
}
