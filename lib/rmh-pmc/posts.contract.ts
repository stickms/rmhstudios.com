/**
 * The RMH PMC newsroom's posts, for the pages the Rust server draws (web-rs `pages/brand_pmc/`). Public: only live
 * posts of this business. Client-safe: types only.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';

export interface PmcStatement {
  title: string;
  date: string;
  description: string;
  /** The body, as `ArticlePage` draws its Markdown. */
  html: string;
  /** The blog's address, unless the release is newsroom-only. */
  canonicalPath: string;
  /** The post's own picture, or the card drawn for it. */
  shareImage: string;
  hasPicture: boolean;
  jsonLd: Record<string, unknown>;
}

export const pmcPostsApi = endpoint<{
  query: { limit?: number };
  res: { posts: PmcPostSummary[] };
}>()({ method: 'GET', path: '/api/rmh-pmc/posts' });

export const pmcStatementApi = endpoint<{
  res: PmcStatement;
}>()({ method: 'GET', path: '/api/rmh-pmc/posts/$slug' });
