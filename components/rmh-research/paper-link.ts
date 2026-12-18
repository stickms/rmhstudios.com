/**
 * Where a paper's address leads. Every paper link on the microsite goes through `paperLink`, so no DOI ever lands in
 * the `$paperId` segment: TanStack encodes a `/` in a normal param as `%2F`, and Apache answers any path holding
 * `%2F` with a 404 before the app sees it. A DOI goes to the splat route instead, whose segments keep their slashes.
 *
 * Client-safe: rows, the search's "resolved" step, the version links, the library, the reader and the paper routes'
 * redirects all read it.
 */
import { redirect } from '@tanstack/react-router';
import { arxivAbsUrl } from '@/lib/rmh-research/scholar/sources';

export type PaperLink =
  | { kind: 'route'; to: '/rmh-research/paper/$paperId'; params: { paperId: string } }
  | { kind: 'route'; to: '/rmh-research/paper/doi/$'; params: { _splat: string } }
  | { kind: 'external'; href: string };

/** A landing URL the site will link to: http or https only. */
function safeUrl(raw: string | null | undefined): string | null {
  const url = raw?.trim();
  return url && /^https?:\/\//i.test(url) ? url : null;
}

/**
 * `W…`, `pmid:`, `pmcid:` and `arxiv:` ids without a slash go to `$paperId`. `doi:` goes to the splat route with the
 * DOI's segments kept. An arXiv id with a slash (`hep-th/9901001`) has no site address, so it goes to arXiv's abstract
 * page. `''` (no address is safe) goes to the row's landing URL. Null when there is nowhere to go.
 */
export function paperLink(id: string, landingUrl?: string | null): PaperLink | null {
  const raw = id.trim();
  if (!raw) {
    const href = safeUrl(landingUrl);
    return href ? { kind: 'external', href } : null;
  }
  const m = /^(doi|pmid|pmcid|arxiv):(.+)$/i.exec(raw);
  if (!m) {
    // An OpenAlex work id, the only bare address.
    if (/^w\d{2,12}$/i.test(raw)) return { kind: 'route', to: '/rmh-research/paper/$paperId', params: { paperId: raw.toUpperCase() } };
    const href = safeUrl(landingUrl);
    return href ? { kind: 'external', href } : null;
  }
  const scheme = (m[1] ?? '').toLowerCase();
  const value = (m[2] ?? '').trim();
  if (scheme === 'doi') {
    // Drop the resolver prefix if a caller passed one, and any empty segment a double slash would make.
    const doi = value.replace(/^https?:\/\/(dx\.)?doi\.org\//i, '').replace(/\/{2,}/g, '/').replace(/^\/|\/$/g, '');
    return doi ? { kind: 'route', to: '/rmh-research/paper/doi/$', params: { _splat: doi.toLowerCase() } } : null;
  }
  if (scheme === 'arxiv' && value.includes('/')) return { kind: 'external', href: arxivAbsUrl(value) };
  return { kind: 'route', to: '/rmh-research/paper/$paperId', params: { paperId: `${scheme}:${value}` } };
}

/** What a list row's title links to, in the shape the paper kit's links take: a route with its params, or a plain address. */
export type PaperTarget = { to: string; params: Record<string, string> } | { href: string };

/** `paperLink` as a kit link target, or null when the row has nowhere to go. */
export function paperTarget(id: string, landingUrl?: string | null): PaperTarget | null {
  const link = paperLink(id, landingUrl);
  if (!link) return null;
  return link.kind === 'external' ? { href: link.href } : { to: link.to, params: link.params };
}

/** The address a splat route's segments stand for. */
export function doiAddressFromSplat(splat: string | undefined): string {
  return `doi:${(splat ?? '').replace(/^\/+|\/+$/g, '').toLowerCase()}`;
}

/**
 * The path a paper link points at, for `head()` and for tests. Encoded the way the router encodes it: a splat keeps
 * its slashes and encodes everything else, so the canonical URL matches the address bar.
 */
export function paperPath(link: PaperLink): string {
  if (link.kind === 'external') return link.href;
  if (link.to === '/rmh-research/paper/doi/$') {
    return `/rmh-research/paper/doi/${link.params._splat.split('/').map(encodeURIComponent).join('/')}`;
  }
  return `/rmh-research/paper/${link.params.paperId}`;
}

/**
 * Throw the router redirect to a paper's own address, for a route loader: a DOI to the splat route, an arXiv id with
 * a slash to arXiv, anything else to `$paperId`.
 */
export function redirectToPaper(link: PaperLink): never {
  if (link.kind === 'external') throw redirect({ href: link.href });
  if (link.to === '/rmh-research/paper/doi/$') throw redirect({ to: link.to, params: link.params });
  throw redirect({ to: link.to, params: link.params });
}
