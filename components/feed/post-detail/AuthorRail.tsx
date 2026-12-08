import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { ContextRail } from '@/components/feed/ContextRail';

export interface AuthorRailUser {
  id: string;
  name?: string | null;
  image?: string | null;
  handle?: string | null;
}

/**
 * The post page's margin (Meniscus, thread pattern): the author, under an "Author" head in the margin's own list style,
 * the row a link to their profile. No Follow here: the page does not know whether the reader already follows them, and a
 * pill that guesses is worse than none. Portalled into the margin,
 * so a phone and a server render never see it, and nothing on the page depends on it.
 */
export function AuthorRail({ user }: { user: AuthorRailUser }) {
  const { t } = useTranslation('feed');
  const name = user.name || t('unknown-user', { defaultValue: 'Unknown' });
  return (
    <ContextRail>
      <section className="site-margin__group">
        <h2 className="site-margin__head">{t('post-author-rail', { defaultValue: 'Author' })}</h2>
        <div className="site-margin__row site-margin__person">
          <Link to={`/u/${user.handle || user.id}` as string} className="site-margin__person-link">
            <UserAvatar src={user.image ?? undefined} alt="" size={40} fallbackName={name} fallback="initials" />
            <span className="site-margin__person-text">
              <bdi className="site-margin__row-title block truncate">{name}</bdi>
              {user.handle && (
                <span className="site-margin__row-meta block truncate">
                  <bdi>@{user.handle}</bdi>
                </span>
              )}
            </span>
          </Link>
        </div>
      </section>
    </ContextRail>
  );
}
