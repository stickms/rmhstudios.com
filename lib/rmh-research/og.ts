/**
 * The link-preview card path for a research page (`lib/rmh-research/api/`).
 * Client-safe: route `head()`s pass it to `buildMeta({ image })`.
 */
import { RESEARCH_CARD_VERSION } from '@/lib/og/static-card-index';
import type { ResearchCardKind } from './research.contract';

export function researchCardPath(kind: ResearchCardKind, id: string): string {
  // A DOI holds `/`, and an encoded slash in a path is refused or decoded by proxies: such ids go in the query.
  if (id.includes('/')) return `/api/og/research/${kind}/address?id=${encodeURIComponent(id)}&v=${RESEARCH_CARD_VERSION}`;
  return `/api/og/research/${kind}/${encodeURIComponent(id)}?v=${RESEARCH_CARD_VERSION}`;
}
