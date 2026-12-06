/**
 * Explore as a modal over the page being read (docs/flyover.md, "Explore over any page"): `~`
 * (`lib/shortcuts/registry.ts`) asks for it through one event, and `components/explore/ExploreModalHost.tsx`, mounted
 * once with the shell's overlays, answers it. A module with no imports, so the shortcut registry reaches it without
 * loading the modal.
 *
 * The open modal is an entry in the browser's history whose address is the page's own with `?explore` added, so Back
 * closes it and the address can be shared. The entry is written past the router (`History.prototype.pushState`), and
 * the host answers the Back that leaves it before the router hears it: the page underneath is never navigated, so it
 * keeps its scroll, its focus and its data, and its loader does not run again. A router navigation to the same route
 * with one more search param would not do: the routes whose `loaderDeps` are their whole search (`/news`, the ladder's
 * lists) would count it as a new match and load again. The helpers here are the pure half: the address with and
 * without the param, and the entry's mark in `history.state`.
 */
export type ExploreModalRequest = 'toggle' | 'open' | 'close';
export const EXPLORE_MODAL_EVENT = 'rmh:explore-modal';

/** The search param that opens the modal on arrival: `/u/maya?explore`. */
export const EXPLORE_PARAM = 'explore';

/** Marks the history entry the modal wrote, beside the router's own keys in `history.state`. */
export const EXPLORE_STATE_KEY = '__rmhExplore';

/** `<html data-explore-modal="open">` while the modal is open (the shortcut's guard reads it). */
export const EXPLORE_OPEN_ATTR = 'data-explore-modal';

export function requestExploreModal(kind: ExploreModalRequest = 'toggle'): void {
  if (typeof window === 'undefined') return;
  window.dispatchEvent(new CustomEvent<ExploreModalRequest>(EXPLORE_MODAL_EVENT, { detail: kind }));
}

/** Explore's own page (and its trailing-slash spelling): the modal never opens over it, since the reader is there. */
export function isExplorePath(pathname: string): boolean {
  return pathname === '/explore' || pathname === '/explore/';
}

/** Split `path?search#hash` without a URL parser, so every other byte of the address stays exactly as it was. */
function split(href: string): { path: string; params: string[]; hash: string } {
  const hashAt = href.indexOf('#');
  const hash = hashAt < 0 ? '' : href.slice(hashAt);
  const rest = hashAt < 0 ? href : href.slice(0, hashAt);
  const q = rest.indexOf('?');
  const path = q < 0 ? rest : rest.slice(0, q);
  const params =
    q < 0
      ? []
      : rest
          .slice(q + 1)
          .split('&')
          .filter(Boolean);
  return { path, params, hash };
}

const isExploreParam = (part: string): boolean => {
  const key = part.split('=')[0] ?? '';
  try {
    return decodeURIComponent(key.replace(/\+/g, ' ')) === EXPLORE_PARAM;
  } catch {
    return key === EXPLORE_PARAM;
  }
};

const join = (path: string, params: string[], hash: string): string =>
  `${path}${params.length ? `?${params.join('&')}` : ''}${hash}`;

/** Whether a location's search (`?a=1&explore`) carries the param. */
export function hasExploreParam(search: string): boolean {
  return split(`?${search.replace(/^\?/, '')}`).params.some(isExploreParam);
}

/** The address with the param removed; every other param, and the hash, unchanged. */
export function withoutExploreParam(href: string): string {
  const { path, params, hash } = split(href);
  return join(
    path,
    params.filter((p) => !isExploreParam(p)),
    hash,
  );
}

/** The address with the param added once, as a bare key (`?explore`), after the page's own params. */
export function withExploreParam(href: string): string {
  const { path, params, hash } = split(href);
  return join(path, [...params.filter((p) => !isExploreParam(p)), EXPLORE_PARAM], hash);
}

/** Whether a `history.state` is the entry the modal wrote. */
export function isExploreEntry(state: unknown): boolean {
  return typeof state === 'object' && state !== null && (state as Record<string, unknown>)[EXPLORE_STATE_KEY] === true;
}

/** `state` marked as the modal's entry, keeping the router's keys so the router reads it as the page it covers. */
export function markExploreEntry(state: unknown): Record<string, unknown> {
  return { ...(typeof state === 'object' && state !== null ? state : {}), [EXPLORE_STATE_KEY]: true };
}

/** `state` with the modal's mark removed. */
export function unmarkExploreEntry(state: unknown): Record<string, unknown> {
  const { [EXPLORE_STATE_KEY]: _mark, ...rest } = (typeof state === 'object' && state !== null ? state : {}) as Record<
    string,
    unknown
  >;
  return rest;
}

type Doc = Pick<Document, 'documentElement' | 'querySelector'> & { location?: Pick<Location, 'pathname'> | null };
const currentDoc = (): Doc | undefined => (typeof document === 'undefined' ? undefined : document);

/** Whether the modal is open now. */
export function exploreModalIsOpen(doc: Doc | undefined = currentDoc()): boolean {
  return doc?.documentElement.getAttribute(EXPLORE_OPEN_ATTR) === 'open';
}

/**
 * Whether the modal may open here: a site page (the shell's `#main-content`, never a full-screen game or app), at any
 * width, but not Explore itself.
 */
export function exploreModalAvailable(doc: Doc | undefined = currentDoc()): boolean {
  if (!doc) return false;
  if (doc.documentElement.classList.contains('app-route') || doc.querySelector('#main-content') === null) return false;
  return !isExplorePath(doc.location?.pathname ?? '');
}
