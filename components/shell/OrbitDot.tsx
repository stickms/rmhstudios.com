import './orbit-stand.css';

/**
 * The orbit full stop a title ends on (orbit-stand.css), for the pages outside the site shell (/reset-password,
 * /offline), which bring the stylesheet with it: a route file never imports one itself (route-css-imports.test.ts).
 * Inside the shell, PageLayout and ColumnHeader draw the same `.page-heading__dot`.
 */
export function OrbitDot() {
  return <span className="page-heading__dot" aria-hidden />;
}
