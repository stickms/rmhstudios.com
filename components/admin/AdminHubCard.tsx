import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';

/**
 * One destination on the /admin dashboard: title, a line when it adds something, the whole row is
 * the link. Every admin entry point (including the per-feature `Admin*Link`
 * components) renders this so the list cannot drift row to row.
 *
 * It renders an `<li>`: the parent is a `rule-cells` list (S9) so the dividers match /services and /ventures. It is a row on a rule, not a card (R3): the name is kept because the
 * per-feature link components import it. The row sits flush with the page
 * gutter, so the target is the full width of the column on a phone.
 */
export function AdminHubCard({
  to,
  title,
  description,
  badge,
}: {
  to: string;
  /** Already translated. */
  title: string;
  /** Already translated. Only when the title does not say what the page does or what it costs to use it. */
  description?: string;
  /** Optional trailing count (e.g. open reports). */
  badge?: ReactNode;
}) {
  return (
    <li className="flex">
      <Link to={to} className="row-hover hub-link-row flex min-w-0 flex-1 items-start gap-3 py-2">
        <span className="min-w-0 flex-1">
          <span className="t-heading flex items-center gap-2 text-site-text">
            <span className="min-w-0">{title}</span>
            {badge}
          </span>
          {description ? <span className="t-body mt-1 block text-site-text-muted">{description}</span> : null}
        </span>
      </Link>
    </li>
  );
}
