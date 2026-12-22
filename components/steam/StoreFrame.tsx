import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { StoreNav } from './StoreNav';

/**
 * The Store's chrome: the store bar with its search, and the column under it. None of it waits for the loader, so the
 * pending page draws the same frame and a search never takes the search box away while its results load.
 */
export function StoreFrame({
  children,
  pending = false,
  ownHeading = false,
}: {
  children: ReactNode;
  pending?: boolean;
  /** The page writes its own h1 (a title's store page), so the frame leaves out its hidden "Store" one. */
  ownHeading?: boolean;
}) {
  const { t } = useTranslation('games-hub');
  return (
    <div
      className="stm-web stm-store"
      aria-busy={pending || undefined}
      data-route-pending={pending ? '' : undefined}
    >
      <StoreNav />
      <main className="stm-col">
        {ownHeading ? null : <h1 className="stm-sr">{t('steam-nav-store', { defaultValue: 'Store' })}</h1>}
        {children}
      </main>
    </div>
  );
}

/** A shelf: a bold heading, an optional grey "See all" at the end, and what it holds. `panel` boxes it, as Steam does. */
export function Shelf({
  id,
  title,
  note,
  all,
  panel = false,
  children,
}: {
  id: string;
  title: string;
  note?: string;
  all?: ReactNode;
  panel?: boolean;
  children: ReactNode;
}) {
  return (
    <section className="stm-shelf" data-panel={panel || undefined} aria-labelledby={id}>
      <div className="stm-shelf-top">
        <div>
          <h2 id={id}>{title}</h2>
          {note ? <p>{note}</p> : null}
        </div>
        {all}
      </div>
      {children}
    </section>
  );
}
