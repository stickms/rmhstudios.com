import { useState } from 'react';
import { Link, useLocation, useNavigate, useSearch } from '@tanstack/react-router';
import { Search } from 'lucide-react';
import { useTranslation } from 'react-i18next';

/** The sub-bar under the top bar on Store pages: Steam's store row, its links at the start and the search at the end. */
export function StoreNav() {
  const { t } = useTranslation('games-hub');
  const pathname = useLocation({
    select: (l) => l.pathname,
  });
  const q = (useSearch({ strict: false }) as { q?: string }).q ?? '';
  const items = [
    {
      to: '/games/store',
      label: t('steam-store-nav-catalog', {
        defaultValue: 'Games and apps',
      }),
    },
    {
      to: '/games/shop',
      label: t('steam-store-nav-shop', {
        defaultValue: 'Points shop',
      }),
    },
    {
      to: '/games/marketplace',
      label: t('steam-store-nav-market', {
        defaultValue: 'Marketplace',
      }),
    },
    {
      to: '/games/membership',
      label: t('steam-store-nav-membership', {
        defaultValue: 'Membership',
      }),
    },
  ] as const;
  return (
    <div className="stm-storebar">
      <div className="stm-storebar-in">
        <nav
          className="stm-storebar-links"
          aria-label={t('steam-nav-store', {
            defaultValue: 'Store',
          })}
        >
          {items.map((i) => (
            <Link key={i.to} to={i.to} aria-current={pathname === i.to ? 'page' : undefined}>
              {i.label}
            </Link>
          ))}
        </nav>
        {/* Keyed by the search in the URL, so clearing it or going back writes the box again. */}
        <StoreSearch key={q} initial={q} />
      </div>
    </div>
  );
}

function StoreSearch({ initial }: { initial: string }) {
  const { t } = useTranslation('games-hub');
  const navigate = useNavigate();
  const [q, setQ] = useState(initial);
  return (
    <form
      className="stm-storebar-search"
      role="search"
      onSubmit={(e) => {
        e.preventDefault();
        void navigate({ to: '/games/store', search: q.trim() ? { q: q.trim() } : {} });
      }}
    >
      <label>
        <span className="stm-sr">{t('steam-search-store', { defaultValue: 'Search the store' })}</span>
        <input
          type="search"
          className="field-bare"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder={t('steam-search-store', { defaultValue: 'Search the store' })}
        />
      </label>
      <button type="submit" aria-label={t('steam-search-go', { defaultValue: 'Search' })}>
        <Search aria-hidden />
      </button>
    </form>
  );
}
