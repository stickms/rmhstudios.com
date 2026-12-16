import { useEffect } from 'react';
import { useQuery } from '@tanstack/react-query';
import ReactMarkdown from 'react-markdown';
import { AnnouncementDiscussion } from '@/components/announcements/AnnouncementDiscussion';
import { AnnouncementRelatedPosts } from '@/components/announcements/AnnouncementRelatedPosts';
import { markdownComponents } from '@/components/blog/markdown-components';
import { listBlogCommentsApi } from '@/lib/blog/blog-comments.contract';
import { apiQuery } from '@/lib/contract/client';

/**
 * The announcement's post, its discussion and its related posts — the heavy half of
 * `SitewideAnnouncementModal`, loaded only once the dialog has the post to show.
 *
 * The modal is part of the shell overlays chunk that every `_site` page loads
 * after `load`. With `react-markdown` (and the unified pipeline under it), the
 * discussion thread and the markdown components imported statically, that was
 * ~40 KB compressed downloaded on every page view, announcement or not — on a 3G
 * link, a second and a half of bandwidth competing with the reader's first tap.
 *
 * Several exports from one module: the modal places them in different slots, and
 * every `lazy()` wrapper resolves the same chunk.
 */
export function AnnouncementPost({ content }: { content: string }) {
  return <ReactMarkdown components={markdownComponents}>{content}</ReactMarkdown>;
}

/**
 * Tells the dialog how many comments the post has, or that it has no discussion (the endpoint answers 404 for a post
 * that is not an announcement), so it can show the count on its tab and pane heading or drop the pane. It reads the
 * discussion's own query, so the two share one request and one cache entry. Renders nothing.
 */
export function AnnouncementDiscussionStatus({
  slug,
  onTotal,
  onUnavailable,
}: {
  slug: string;
  onTotal: (total: number) => void;
  onUnavailable: () => void;
}) {
  const { data, isError } = useQuery({
    ...apiQuery(listBlogCommentsApi, { params: { slug } }),
    retry: false,
  });
  useEffect(() => {
    if (data) onTotal(data.total);
  }, [data, onTotal]);
  useEffect(() => {
    if (isError) onUnavailable();
  }, [isError, onUnavailable]);
  return null;
}

export { AnnouncementDiscussion, AnnouncementRelatedPosts };
