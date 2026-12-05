import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Search } from 'lucide-react';
import { useSession } from '@/components/Providers';

/**
 * The bar across the top of every site page, as shopify.com/editions sets its own: the name, two links, and one white
 * pill at the end (owner, 2026-12-05: "copy shopify 1:1"). It is fixed and 50px tall (60px on a phone), and the shell
 * pads the page by its height (editions.css). Signed out, the pill is "Sign in"; signed in, it is "Create".
 */
export function EditionsBar() {
  const { t } = useTranslation('feed');
  const { data: session, isPending } = useSession();
  return (
    <header className="ed-bar">
      <Link to="/" className="ed-bar__brand">
        RMH Studios
      </Link>
      <nav className="ed-bar__links" aria-label={t('shell-bar', { defaultValue: 'Site' })}>
        <Link to="/explore" search={{ q: '', tab: 'top' }} className="ed-bar__link">
          {t('shell-explore', { defaultValue: 'Explore' })}
        </Link>
        <Link to="/explore" search={{ q: '', tab: 'top' }} className="ed-bar__link">
          {t('shell-search', { defaultValue: 'Search' })}
          <Search className="size-3.5" aria-hidden />
        </Link>
      </nav>
      {isPending ? (
        <span className="ed-bar__pill" aria-hidden data-pending="" />
      ) : session ? (
        <Link to="/create" className="ed-bar__pill">
          {t('shell-create', { defaultValue: 'Create' })}
        </Link>
      ) : (
        <Link to="/login" search={{ callbackURL: undefined }} className="ed-bar__pill">
          {t('shell-sign-in', { defaultValue: 'Sign in' })}
        </Link>
      )}
    </header>
  );
}
