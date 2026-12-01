/**
 * The router, as far as an island can use it: `Link` is an anchor and `useNavigate` is a page load.
 *
 * An island is built outside the site's route graph and mounted on a page that has no router (the reading island on a
 * Log served without the app; vite.islands.config.ts aliases `@tanstack/react-router` to this file, for the widget build
 * only). Shared components reach for `Link` (a link to a library tab, a study deck) and `useNavigate` (share a highlight),
 * and the real ones throw without a `RouterProvider`. Here a link is a real link that loads the next page, which is what
 * leaving a page with no app is. Only what an island's components use is implemented; an unsupported export fails the
 * island build, loudly, instead of failing in a reader's browser.
 */
import type { AnchorHTMLAttributes, ReactNode } from 'react';

type Dict = Record<string, unknown>;

interface Target {
  to?: string;
  params?: Dict;
  search?: unknown;
  hash?: string;
}

function search(value: unknown): string {
  if (!value || typeof value !== 'object') return '';
  const out = new URLSearchParams();
  for (const [k, v] of Object.entries(value as Dict)) {
    if (v === undefined || v === null || v === '') continue;
    out.set(k, String(v));
  }
  const s = out.toString();
  return s ? `?${s}` : '';
}

/** The URL a router `to`/`params`/`search`/`hash` stands for. */
export function hrefFor({ to = '/', params, search: query, hash }: Target): string {
  const path = to.replace(/\$([A-Za-z0-9_]+)/g, (_, key: string) => encodeURIComponent(String(params?.[key] ?? '')));
  return `${path}${search(query)}${hash ? `#${hash.replace(/^#/, '')}` : ''}`;
}

type LinkProps = Target &
  Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'children'> & {
    children?: ReactNode | ((state: { isActive: boolean; isTransitioning: boolean }) => ReactNode);
    // Router-only options: accepted so call sites type-check and keep working, and ignored.
    activeProps?: unknown;
    inactiveProps?: unknown;
    activeOptions?: unknown;
    preload?: unknown;
    preloadDelay?: unknown;
    replace?: unknown;
    resetScroll?: unknown;
    viewTransition?: unknown;
    mask?: unknown;
    from?: unknown;
    reloadDocument?: unknown;
    startTransition?: unknown;
    hashScrollIntoView?: unknown;
    ignoreBlocker?: unknown;
    disabled?: unknown;
    state?: unknown;
  };

export function Link({
  to,
  params,
  search: query,
  hash,
  children,
  activeProps: _activeProps,
  inactiveProps: _inactiveProps,
  activeOptions: _activeOptions,
  preload: _preload,
  preloadDelay: _preloadDelay,
  replace: _replace,
  resetScroll: _resetScroll,
  viewTransition: _viewTransition,
  mask: _mask,
  from: _from,
  reloadDocument: _reloadDocument,
  startTransition: _startTransition,
  hashScrollIntoView: _hashScrollIntoView,
  ignoreBlocker: _ignoreBlocker,
  disabled: _disabled,
  state: _state,
  ...rest
}: LinkProps) {
  return (
    <a href={hrefFor({ to, params, search: query, hash })} {...rest}>
      {typeof children === 'function' ? children({ isActive: false, isTransitioning: false }) : children}
    </a>
  );
}

export function useNavigate() {
  return (target: Target & { replace?: boolean }): Promise<void> => {
    const href = hrefFor(target);
    if (target.replace) window.location.replace(href);
    else window.location.assign(href);
    return Promise.resolve();
  };
}

/** There is no router in an island: `hooks/useSiteNavigate` reads `undefined` as "leave with a page load". */
export function useRouter(_options?: { warn?: boolean }): undefined {
  return undefined;
}
