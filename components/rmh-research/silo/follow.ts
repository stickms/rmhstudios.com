/**
 * Where a sheet's target leads, as pure data. The room's `follow` (Room.tsx) builds the router's location from this, and
 * the parity test resolves the wall's sheets through `hrefOfNav`, so the wall and the room cannot drift apart.
 */
import { paperLink } from '../paper-link';
import { PAGE_TO, type SiloTarget } from './silo-data';

export type NavOf = { to: string; params?: Record<string, string>; search?: Record<string, string> } | { href: string };

/** The navigation a target stands for, or null when it leaves the site or goes nowhere. */
export function navOf(target: SiloTarget): NavOf | null {
  switch (target.kind) {
    case 'paper': {
      const link = paperLink(target.workId);
      if (!link || link.kind === 'external') return null;
      return { to: link.to, params: link.params as Record<string, string> };
    }
    case 'reader':
      return { to: '/rmh-research/read/$paperId', params: { paperId: target.workId } };
    case 'researcher':
      return { to: '/rmh-research/authors/$authorId', params: { authorId: target.id } };
    case 'field':
      return { to: '/rmh-research/fields/$fieldId', params: { fieldId: target.slug } };
    case 'search':
      return { to: '/rmh-research/search', search: { q: target.q } };
    case 'page':
      return { to: PAGE_TO[target.page] };
    case 'href':
      return { href: target.href };
    default:
      return null;
  }
}

/** The address a navigation builds, without a router. */
export function hrefOfNav(nav: NavOf): string {
  if ('href' in nav) return nav.href;
  let path = nav.to;
  for (const [k, v] of Object.entries(nav.params ?? {})) path = path.replace(k === '_splat' ? '$' : `$${k}`, v);
  const q = nav.search ? new URLSearchParams(nav.search).toString() : '';
  return q ? `${path}?${q}` : path;
}

/** A results address spends the indexes' allowances: it is never loaded ahead. */
export function neverPreload(target: SiloTarget): boolean {
  return target.kind === 'search' || (target.kind === 'href' && /^\/rmh-research\/search(\?|$)/.test(target.href));
}
