/**
 * A router `Link` for any RMH Capital address. A dynamic path (a business, a deal, an article) becomes its typed
 * `$param` route, so there is one place that knows the params. Every page change runs as a view transition (the
 * old page slides toward the inline start, the new one in from the inline end; styles/motion.css), except under
 * reduced motion or "Motion: Still" and for a change of hash only.
 *
 * A plain click on a link to one of the journey's chapters while the journey is mounted does not navigate: the
 * journey eases its tape to that chapter (or to the element `hash` names in it) and then changes the address
 * (tape/store `chapterTravel`, tape/Chapter.tsx). From any other page the link navigates, and the journey opens at
 * that chapter.
 *
 * `aria-current` is only ever the one the caller passes (the top bar and the menu pass `isCurrent(...)`). The
 * router's own active marking would put `aria-current="page"` on every link to an ancestor of the address (the
 * wordmark and "Home" on every page, "Transactions" from inside a deal); the anchor drops it.
 */
import type { AnchorHTMLAttributes, MouseEvent, Ref } from 'react';
import { createLink } from '@tanstack/react-router';
import { prefersReducedMotion } from '../tape/prefers';
import { chapterTravel } from '../tape/store';

export type CapStaticTo =
  | '/rmh-capital'
  | '/rmh-capital/firm'
  | '/rmh-capital/platform'
  | '/rmh-capital/history'
  | '/rmh-capital/team'
  | '/rmh-capital/businesses'
  | '/rmh-capital/deals'
  | '/rmh-capital/insights'
  | '/rmh-capital/careers'
  | '/rmh-capital/contact';
export type CapTo =
  | CapStaticTo
  | `/rmh-capital/businesses/${string}`
  | `/rmh-capital/deals/${string}`
  | `/rmh-capital/insights/${string}`
  | `/rmh-capital/careers/apply/${string}`;

export type CapLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {
  to: CapTo;
  search?: { type?: string; program?: string };
  /** A fragment, without the `#`. */
  hash?: string;
  ref?: Ref<HTMLAnchorElement>;
};

type CapAnchorProps = AnchorHTMLAttributes<HTMLAnchorElement> & {
  ref?: Ref<HTMLAnchorElement>;
  /** The caller's `aria-current`, carried past the router, which writes its own over `aria-current`. */
  rcCurrent?: AnchorHTMLAttributes<HTMLAnchorElement>['aria-current'];
  disabled?: boolean;
  'data-status'?: string;
};

/** The anchor the router renders: the router's active state stays off the element; the caller's stays on. */
function CapAnchor({
  rcCurrent,
  'aria-current': _routerCurrent,
  'data-status': _routerStatus,
  disabled: _disabled,
  children,
  ...rest
}: CapAnchorProps) {
  return (
    <a {...rest} aria-current={rcCurrent}>
      {children}
    </a>
  );
}

const RouterLink = createLink(CapAnchor);

/** No `active` class either: nothing styles it, and current state is the caller's `aria-current` alone. */
const NO_PROPS = {};

/** The transition types, or false to navigate without one. Read when the navigation starts. */
const VIEW_TRANSITION = {
  types: ({ pathChanged }: { pathChanged: boolean }) => {
    if (!pathChanged || prefersReducedMotion()) return false as const;
    return [document.documentElement.dir === 'rtl' ? 'rc-page-rtl' : 'rc-page'];
  },
};

export function CapLink({ to, search, hash, 'aria-current': current, onClick, ...rest }: CapLinkProps) {
  const vt = VIEW_TRANSITION;
  // Runs before the router's own click handler, which navigates only if this one did not prevent it.
  const travel = (e: MouseEvent<HTMLAnchorElement>) => {
    onClick?.(e);
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    if (rest.target && rest.target !== '_self') return;
    if (chapterTravel.to?.(to, hash)) e.preventDefault();
  };
  const own = { rcCurrent: current, activeProps: NO_PROPS, viewTransition: vt, hash, ...rest, onClick: travel };
  const biz = /^\/rmh-capital\/businesses\/([^/]+)$/.exec(to);
  if (biz) return <RouterLink to="/rmh-capital/businesses/$id" params={{ id: biz[1]! }} {...own} />;
  const deal = /^\/rmh-capital\/deals\/([^/]+)$/.exec(to);
  if (deal) return <RouterLink to="/rmh-capital/deals/$id" params={{ id: deal[1]! }} {...own} />;
  const apply = /^\/rmh-capital\/careers\/apply\/([^/]+)$/.exec(to);
  if (apply)
    return (
      <RouterLink
        to="/rmh-capital/careers/apply/$track"
        params={{ track: apply[1]! }}
        search={{ program: search?.program }}
        {...own}
      />
    );
  const ins = /^\/rmh-capital\/insights\/([^/]+)$/.exec(to);
  if (ins) return <RouterLink to="/rmh-capital/insights/$slug" params={{ slug: ins[1]! }} {...own} />;
  if (to === '/rmh-capital/contact') return <RouterLink to="/rmh-capital/contact" search={{ type: search?.type }} {...own} />;
  return <RouterLink to={to as CapStaticTo} {...own} />;
}

/**
 * The `aria-current` for a link in the top bar or the menu: `page` on the page it names, `true` (the section the
 * reader is in) on its children, such as Transactions from a deal. Home is never a section, so it is current only on
 * itself.
 */
export function isCurrent(pathname: string, to: string): 'page' | 'true' | undefined {
  const p = pathname.replace(/\/$/, '');
  if (p === to) return 'page';
  if (to === '/rmh-capital') return undefined;
  return p.startsWith(`${to}/`) ? 'true' : undefined;
}
