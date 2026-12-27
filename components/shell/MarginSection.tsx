import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { ChevronRight } from 'lucide-react';

/**
 * One section of the margin: a hairline across the column, its title, then its rows. With `to`, the title is the way to
 * the page the section is a sample of, and says so with a chevron. The rows are `.site-margin__row`s of one fixed height
 * (site-shell.css), which is what lets the reserve hold exactly their room (MarginListsReserve).
 */
export function MarginSection({ title, to, children }: { title: string; to?: string; children: ReactNode }) {
  return (
    <section className="site-margin__group">
      <h2 className="site-margin__head">
        {to ? (
          <Link to={to} className="site-margin__head-link">
            {title}
            <ChevronRight aria-hidden className="rtl:-scale-x-100" />
          </Link>
        ) : (
          title
        )}
      </h2>
      {children}
    </section>
  );
}
