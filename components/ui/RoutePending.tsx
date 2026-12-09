import { useContext, useLayoutEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { markRouteArrival } from '@/components/ui/arrive';
import { RadialLoader } from '@/components/ui/radial-loader';
import { SkeletonText } from '@/components/ui/skeleton';
import { ShellLayoutContext } from '@/components/feed/shell-context';

/**
 * Default `pendingComponent` for the router (see `app/router.tsx`).
 *
 * Route loaders block navigation; without a pending fallback the old page just freezes until the new loader resolves.
 * This only appears once a loader has been pending past the router's `defaultPendingMs`, so fast navigations never
 * flash it. A route whose layout is known draws its own `pendingComponent` (its real chrome, with only the waiting
 * content as skeleton: `/games`, the post page, the profile …); this is the fallback for every other route, so it
 * must not pretend to know a layout it does not:
 *
 * - `_site` pages: the column every `PageLayout` page has, at its real measure, with a title-sized line where the
 *   page's `t-title` will be and a few plain rows on rules under it. It used to draw a 56px bordered header bar (no
 *   Steel page has one) and three avatar-and-text "posts", so a settings page, a wallet or a table loaded as a fake
 *   feed and then jumped into a different shape.
 * - Full-screen routes (games, apps, login, legal) own their whole viewport, each in its own layout and palette. They
 *   used to get a centred avatar over text lines, which looks like none of them. They get the page's own ground with
 *   one ring in the middle: an honest "loading" that cannot be the wrong shape, in whatever colour the app's text is.
 */
export function RoutePending() {
  // `SiteLayout` provides this context around its `<Outlet>`, so it's `true` whenever we're rendering a pending shell
  // page and `false` on full-screen routes (which own their whole viewport).
  const inShell = useContext(ShellLayoutContext);
  // Steel M9: when this gives way to the page it was standing in for, the page fades in rather than popping.
  useLayoutEffect(() => () => markRouteArrival(inShell ? 'site' : 'app'), [inShell]);

  return inShell ? <SitePagePending /> : <AppPagePending />;
}

/**
 * Shell-page placeholder: the shell-owned column at `PageLayout`'s geometry (`page-heading` then `page-content`), so
 * the title lands where the line was and nothing moves sideways or down.
 */
export function SitePagePending({ rows = 4 }: { rows?: number }) {
  const { t } = useTranslation('c-ui');
  const label = t('loading', { defaultValue: 'Loading…' });
  return (
    <div data-route-pending="" className="contents">
      {/* The same measure as `AnimatedMain` (a plain div, not another <main>: the `_site` layout owns the landmark). */}
      <div role="status" aria-label={label} aria-busy="true" data-slot="site-main-column" className="w-full min-w-0 pb-dock">
        <div className="page-heading">
          <div className="page-heading__content">
            <SkeletonText variant="t-title" widths={['11ch']} className="min-w-0 flex-1" />
          </div>
        </div>
        <div data-slot="page-content" className="min-w-0">
          <PendingRows rows={rows} />
        </div>
        <span className="sr-only">{label}</span>
      </div>
    </div>
  );
}

/** The plain rows on rules a pending page draws where its content will be. */
export function PendingRows({ rows = 4 }: { rows?: number }) {
  return Array.from({ length: rows }, (_, i) => (
    <div key={i} className="rule-row py-3.5" aria-hidden>
      <SkeletonText variant="t-body" widths={[i % 2 ? '52%' : '38%']} />
      <SkeletonText variant="t-meta" widths={[i % 2 ? '30%' : '44%']} />
    </div>
  ));
}

/**
 * The pending view of a child route whose layout route draws the page's title and tab strip (`/create`'s tabs): the
 * layout stays on screen through the load, so this draws only the rows under it, and the page that replaces it takes
 * the fade on those rows alone (`markRouteArrival('held')`). The router's default would draw a second title line inside
 * the layout and fade the whole column, title and strip included.
 */
export function HeldBodyPending() {
  const { t } = useTranslation('c-ui');
  useLayoutEffect(() => () => markRouteArrival('held'), []);
  return (
    <div role="status" aria-label={t('loading', { defaultValue: 'Loading…' })} aria-busy="true" className="min-w-0">
      <PendingRows />
    </div>
  );
}

/** Full-screen placeholder: the route's own ground (no surface of ours on top of it) and one ring, centred. */
function AppPagePending() {
  const { t } = useTranslation('c-ui');
  return (
    <div data-route-pending="" className="grid min-h-dvh place-items-center">
      {/* The ground is the app's, which this cannot know (a dark library, a light game): a white ring blended by
          difference reads as light on a dark ground and dark on a light one. */}
      <span className="inline-flex" style={{ color: 'white', mixBlendMode: 'difference' }}>
        <RadialLoader size={28} label={t('loading', { defaultValue: 'Loading…' })} />
      </span>
    </div>
  );
}
