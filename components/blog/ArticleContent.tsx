/**
 * An article's `<article>`: the byline, the cover, the takeaways, the body with its reading features, and what follows
 * it. It is the part of a Log page that is interactive, so it is the part that is rendered twice with the same code:
 * by the route (`app/routes/_site/blog/$slug.tsx`) inside the app, and, for a signed-out reader whose page is served
 * without the app, by the reading island (`components/reading/island.tsx`), which hydrates this markup in place.
 *
 * Three slots, because they are the things the island leaves out and may leave out because they render nothing there:
 *  - `follow`: the follow controls, which render nothing for a signed-out reader (and reach the whole app's `Providers`);
 *  - `ads`: an ad unit, which draws nothing without a publisher id (and the island is only used when there is none);
 *  - `discussion`: an announcement's thread, and an announcement is never served as an island.
 * An island that omitted something that DID render would not match the server's markup, so the decision to use the island
 * (lib/blog/static-article.ts) is made on exactly those conditions: signed out, no publisher id, not an announcement.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { readingTimeMinutes } from '@/lib/reading-time';
import { Badge } from '@/components/ui/badge';
import { BlurImage } from '@/components/ui/BlurImage';
import { ShareButton } from '@/components/blog/ShareButton';
import { ArticleTakeaways } from '@/components/blog/ArticleTakeaways';
import { ArticleBody } from '@/components/reading/ArticleBody';
import { liquidVTName } from '@/lib/view-transition';

/** What the article needs of a post: the fields the loader picks, as plain data (the island receives them as JSON). */
export interface ArticlePost {
  title: string;
  date: string;
  content: string;
  image?: string | null;
  tags?: string[] | null;
  announcement?: boolean | null;
  business?: string | null;
  status?: string | null;
}

export function ArticleContent({
  post,
  slug,
  passage,
  follow,
  businessName,
  ads,
  discussion,
}: {
  post: ArticlePost;
  slug: string;
  /** The `?p=` passage code, if any. */
  passage?: string;
  /** The follow controls (members only; nothing for a signed-out reader). */
  follow?: ReactNode;
  /** An announcement's business, for its byline label. Not needed for any other post. */
  businessName?: string;
  ads?: ReactNode;
  discussion?: ReactNode;
}) {
  const { t } = useTranslation('pages');
  const { t: ts } = useTranslation('log-drafts');

  const tags = post.tags ?? [];
  const image = post.image ?? undefined;
  const isAnnouncement = post.announcement === true;
  const minutes = readingTimeMinutes(post.content);

  return (
    <article className="space-y-6 pb-12">
      {/* Admins only: a Log that is not live shows to them at its real address, under this banner. Nobody
          else can reach it (the loader answers 404), and the page is never cached. */}
      {post.status && post.status !== 'published' ? (
        <p role="status" className="t-label border-b border-site-border pb-3 text-site-text">
          {post.status === 'scheduled'
            ? ts('blog-scheduled-banner', {
                defaultValue: 'Scheduled — only admins can see this until it publishes',
              })
            : ts('blog-draft-banner', { defaultValue: 'Draft — only admins can see this' })}
        </p>
      ) : null}
      {/* The byline: date, reading time and tags in `t-meta`, with Share at the end. */}
      <div
        className="flex flex-wrap items-center gap-x-4 gap-y-2"
        style={{ viewTransitionName: liquidVTName('blog', slug) }}
      >
        {isAnnouncement ? (
          <span className="t-meta">
            {businessName} · {t('blog-announcement-label', { defaultValue: 'Announcement' })}
          </span>
        ) : null}
        <span className="t-meta">{post.date}</span>
        {minutes > 0 ? (
          <span className="t-meta">
            {t('blog-reading-time', { defaultValue: '{{minutes}} min read', minutes })}
          </span>
        ) : null}
        {tags.map((tag) => (
          <Badge key={tag}>#{tag}</Badge>
        ))}
        <div className="ms-auto flex flex-wrap items-center gap-2">
          {/* Members only: both follow controls render nothing when signed out. */}
          {follow}
          <ShareButton slug={slug} />
        </div>
      </div>

      {image && (
        <div className="overflow-hidden rounded-site border border-site-border bg-site-bg-subtle">
          <BlurImage
            src={image}
            alt={post.title}
            fit="cover"
            width={1280}
            quality={85}
            sizes="100vw"
            className="w-full"
            imgClassName="w-full"
            // The only priority image on this page — see the preload in
            // the route's `head()`, which must be given these same props.
            priority
          />
        </div>
      )}

      {/* Above the body, because its whole job is to help someone decide
          whether to read it. Renders nothing until (and unless) the
          takeaways arrive. */}
      <ArticleTakeaways slug={slug} />

      {/* The body is the article's spine (ArticleBody): each section heading is a station, the paragraphs hang under it
          as `t-prose`. `markdownComponents` carries all of the body's styling. */}
      <ArticleBody kind="blog" slug={slug} content={post.content} title={post.title} passage={passage} />

      {/* Below the body, after the reader has the post. */}
      {ads}

      <p className="t-meta max-w-2xl border-t border-site-border pt-4">
        {t('end-of-log', { defaultValue: 'End of Log' })}
      </p>

      {/* Only an announcement has a discussion; it sits below the article, so reading on leads into it. */}
      {discussion}
    </article>
  );
}
