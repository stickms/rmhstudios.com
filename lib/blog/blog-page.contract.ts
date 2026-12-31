/**
 * Contract for a Log as the Rust page of /blog/$slug draws it (web-rs/crates/ui/src/pages/blog.rs). Client-safe.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { Footnote } from '@/lib/reading/footnotes';
import type { OutlineItem } from '@/lib/reading/outline';

export interface BlogPage {
  title: string;
  date: string;
  description: string;
  /** The Markdown, with picture sizes written on and footnote references turned into links. */
  body: string;
  notes: Footnote[];
  outline: OutlineItem[];
  minutes: number;
  tags: string[];
  announcement: boolean;
  /** An announcement's business, for its byline. */
  businessName: string | null;
  cover: string | null;
  /** The share picture: the cover, or the card drawn from the post. */
  image: { url: string; card: boolean };
  /** The schema.org node. */
  jsonLd: Record<string, unknown>;
  /** The page has something only React draws: an ad unit, glossary links, marked passages or public notes. */
  react: boolean;
}

/** A live Log. 404 for any other, a draft included. */
export const getBlogPageApi = endpoint<{
  res: BlogPage;
}>()({ method: 'GET', path: '/api/blog/$slug/page' });
