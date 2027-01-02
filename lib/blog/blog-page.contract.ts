/**
 * Contract for a Log as the Rust page of /blog/$slug draws it (web-rs/crates/pages/people/src/blog.rs). Client-safe.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { GlossaryTermView } from '@/lib/reading/schema';

export interface BlogPage {
  title: string;
  date: string;
  description: string;
  /** The Markdown, with picture sizes written on. */
  content: string;
  /** The terms the reader's page links in it. */
  glossary: GlossaryTermView[];
  /** Anything but `published` is shown to an admin alone, and kept by nobody. */
  status: 'published' | 'draft' | 'scheduled';
  tags: string[];
  announcement: boolean;
  /** An announcement's business, for its byline. */
  businessName: string | null;
  cover: string | null;
  /** The share picture: the cover, or the card drawn from the post. */
  image: { url: string; card: boolean };
  /** The schema.org node. */
  jsonLd: Record<string, unknown>;
}

/** A live Log; to an admin, a draft or scheduled one as well. 404 for anything else. */
export const getBlogPageApi = endpoint<{
  res: BlogPage;
}>()({ method: 'GET', path: '/api/blog/$slug/page' });
