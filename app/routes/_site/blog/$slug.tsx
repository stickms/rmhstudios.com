/**
 * Blog Post Route — /blog/$slug
 *
 * Lives under `_site/` so it renders inside the standard radial shell with
 * `PageLayout` owning the title, lede and back link — the same move
 * `/builds/$slug` and `/user-builds/$slug` made. It used to be a top-level
 * full-screen route that re-typed its own `pt-20 pb-20 min-h-screen` frame, a
 * hand-rolled back link and a `text-4xl md:text-5xl font-semibold` title clamp
 * beside the shared display scale.
 *
 * The public URL is unchanged — only the layout nesting moved.
 */

import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { objectInput, stringParam } from '@/lib/route/server-fn-input';
import { getRequest, setResponseHeader } from '@tanstack/react-start/server';
import { getRequestSession } from '@/lib/auth-session.server';
import { useTranslation } from 'react-i18next';

import { PageLayout } from '@/components/feed/PageLayout';
import { AdSlot } from '@/components/ads/AdSlot';
import { blurImagePreload } from '@/components/ui/BlurImage';
import { AnnouncementDiscussion } from '@/components/announcements/AnnouncementDiscussion';
import { AnnouncementRelatedPosts } from '@/components/announcements/AnnouncementRelatedPosts';
import { ArticleContent, type ArticlePost } from '@/components/blog/ArticleContent';
import { FollowButton } from '@/components/reading/FollowButton';
import { FollowTagMenu } from '@/components/reading/FollowTagMenu';
import { getBusiness } from '@/lib/businesses';
import { ADSENSE_CLIENT_ID } from '@/lib/ads/adsense';
import { decideStaticArticle } from '@/lib/blog/static-article';
import { DEFAULT_LOCALE } from '@/lib/i18n/config';
import { parseLocaleCookie, resolveLocale } from '@/lib/i18n/resolve';
import { readingIslandHead } from '@/lib/islands/reading-island.server';
import { useIsBareDocument } from '@/lib/static-document';
import {
  READING_ISLAND_DATA_ID,
  READING_ISLAND_ID,
  pickArticlePost,
  serializeReadingIslandData,
} from '@/components/reading/island-data';
import { getPostBySlug } from '@/lib/blog';
import { withImageSizes } from '@/lib/blog/image-sizes.server';
import { parsePassageSearch } from '@/lib/library/passage-search';
import { buildCanonical, buildMeta, ogCardPath, SITE_URL } from '@/lib/seo';
import { articleSchema, jsonLdScript } from '@/lib/schema';

const fetchPost = createServerFn({ method: 'GET' })
  .validator((input: { slug: string; p?: string }) => {
    const fields = objectInput(input);
    return { slug: stringParam(fields.slug as string), p: parsePassageSearch(fields.p) };
  })
  .handler(async ({ data: { slug, p } }) => {
    // A draft or scheduled Log exists only for admins: everyone else gets the same 404 as a Log that was never
    // written, and an admin's view is never stored by a shared cache (s03-05, FR-2/FR-3). The session is read
    // only when there is a session cookie (`getRequestSession` short-circuits an anonymous request).
    const session = await getRequestSession();
    const isAdmin = (session?.user as { isAdmin?: boolean } | undefined)?.isAdmin === true;
    // `getPostBySlug` throws on a missing row; convert that into the router's
    // 404 so the shell renders `components/errors/NotFound` instead of the
    // error boundary (page-consistency.md §3 "States").
    try {
      const post = await getPostBySlug(
        slug,
        [
          'title',
          'date',
          'description',
          'content',
          'image',
          'tags',
          'announcement',
          'business',
          'status',
          'publishAt',
        ],
        { admin: isAdmin },
      );
      // Each local picture carries its size, so its figure keeps its place while it loads (lib/blog/image-sizes.server).
      if (typeof post.content === 'string') post.content = await withImageSizes(post.content);
      if (post.status !== 'published') {
        setResponseHeader('Cache-Control', 'private, no-store');
      }
      // May this request get the page without the app, plus the reading island? lib/blog/static-article.ts says when,
      // and why each condition is there. It is also false unless the island is built (dev, or before `build:islands`).
      const request = getRequest();
      const cookie = request.headers.get('cookie');
      const staticDocument =
        !isAdmin &&
        decideStaticArticle(
          {
            enabled: process.env.STATIC_ARTICLES !== '0',
            cookie,
            saveData: request.headers.get('save-data'),
            locale: resolveLocale({
              cookie: parseLocaleCookie(cookie),
              acceptLanguage: request.headers.get('accept-language'),
            }),
            defaultLocale: DEFAULT_LOCALE,
            adsConfigured: ADSENSE_CLIENT_ID !== '',
          },
          post,
          { p },
        ) &&
        readingIslandHead() !== null;
      // Written onto the post rather than spread into a new object: the loader's data type stays the post's own
      // (a spread loses the record's index signature in the server function's inferred return type).
      post.staticDocument = staticDocument;
      return post;
    } catch {
      // Also never cached: a 404 held at the edge would keep a Log that is scheduled for later from appearing
      // when it publishes.
      setResponseHeader('Cache-Control', 'private, no-store');
      throw notFound();
    }
  });

export const Route = createFileRoute('/_site/blog/$slug')({
  // For a signed-out reader the page is served without the app and with a small island for the article's interactive parts
  // (lib/blog/static-article.ts, docs/article-islands-spike.md); the loader says per request. On unless STATIC_ARTICLES=0.
  staticData: { staticDocument: 'by-loader' },
  // `p` is a passage link (lib/library/passage-link.ts): the reader scrolls to it; the canonical URL stays the article's.
  validateSearch: (search: Record<string, unknown>) => {
    const p = parsePassageSearch(search.p);
    return p ? { p } : {};
  },
  loaderDeps: ({ search }) => ({ p: search.p }),
  loader: ({ params, deps }) => fetchPost({ data: { slug: params.slug, p: deps.p } }),
  head: ({ loaderData, params }) => {
    const title = (loaderData?.title as string) ?? 'Post';
    const description = (loaderData?.description as string) ?? '';
    const image = loaderData?.image as string | undefined;
    // The island's tags, for the server render of a static article only (the shell keeps them and drops the app's).
    const island = import.meta.env.SSR && loaderData?.staticDocument === true ? readingIslandHead() : null;
    return {
      // A post that chose a hero image shares that image; the rest — most of the
      // archive — get a rendered devlog card instead of the site-wide default,
      // which named neither the post nor the blog. `buildMeta` also supplies the
      // Twitter tags and the absolute URL this head used to omit entirely.
      meta: buildMeta({
        title: `${title} | RMH Studios Devlog`,
        description,
        path: `/blog/${params.slug}`,
        image: image || ogCardPath('blog', params.slug),
        imageAlt: image ? title : `${title} — a devlog post on RMH Studios.`,
        // A post's own hero art is whatever shape the author uploaded, so the
        // 1200×630 claim would be a lie for it.
        imageSize: image ? null : undefined,
        type: 'article',
      }),
      links: [
        buildCanonical(`/blog/${params.slug}`),
        // The cover is this page's LCP element (a full-bleed 1280px image above
        // the body copy), and the loader already knows its URL — so the fetch
        // can start from the HTML instead of waiting for layout to reach the
        // <img>. `blurImagePreload` derives href/imagesrcset/imagesizes from the
        // same helpers `BlurImage` uses, so the preload and the <img> resolve to
        // the same candidate and the image is downloaded once. The props below
        // must stay in sync with the <BlurImage> in the body.
        ...(image
          ? [blurImagePreload({ src: image, width: 1280, quality: 85, sizes: '100vw' })]
          : []),
        {
          rel: 'alternate',
          type: 'application/rss+xml',
          title: 'RMH Studios — Blog',
          href: `${SITE_URL}/blog/rss.xml`,
        },
        ...(island?.links ?? []),
      ],
      scripts: [
        ...(loaderData
          ? [
              jsonLdScript(
                articleSchema({
                  title: loaderData.title as string,
                  description: loaderData.description as string | undefined,
                  datePublished: loaderData.date as string | undefined,
                  path: `/blog/${params.slug}`,
                  type: 'BlogPosting',
                }),
              ),
            ]
          : []),
        ...(island?.scripts ?? []),
      ],
    };
  },
  component: BlogPost,
});

function BlogPost() {
  const post = Route.useLoaderData();
  const { slug } = Route.useParams();
  const { p: passage } = Route.useSearch();
  const { t } = useTranslation('pages');
  const isAnnouncement = post.announcement === true;
  const tags = (post.tags as string[] | undefined) ?? [];
  const business = getBusiness(typeof post.business === 'string' ? post.business : null);
  // The server render of a page served without the app: the article is drawn exactly as the island will draw it, inside
  // the element it hydrates (the follow controls, ads and discussion render nothing for this request, so leaving them out
  // changes no markup), with its data beside it.
  const bare = useIsBareDocument();
  const islandPost = pickArticlePost(post as unknown as Record<string, unknown>);

  return (
    <PageLayout
      title={post.title as string}
      description={post.description as string}
      backTo="/library"
      backLabel={t('back-to-logs', { defaultValue: 'Back to Logs' })}
      // A post title is a sentence, not a page name — it has to wrap, and it takes its direction from its own words.
      wrapTitle
      userText
    >
      {bare ? (
        <>
          <div id={READING_ISLAND_ID} style={{ display: 'contents' }}>
            <ArticleContent post={islandPost} slug={slug} />
          </div>
          <script
            type="application/json"
            id={READING_ISLAND_DATA_ID}
            dangerouslySetInnerHTML={{ __html: serializeReadingIslandData({ slug, post: islandPost }) }}
          />
        </>
      ) : (
      <ArticleContent
        post={post as unknown as ArticlePost}
        slug={slug}
        passage={passage}
        businessName={business.name}
        // Members only: both render nothing when signed out.
        follow={
          <>
            <FollowButton kind="blog" />
            <FollowTagMenu tags={tags} />
          </>
        }
        // Below the body, after the reader has the post. `AdSlot` renders nothing for members, for anyone who hasn't
        // answered the cookie banner, and when no publisher id is configured — see lib/ads/adsense.ts.
        ads={<AdSlot placement="article-end" />}
        // Only an announcement has a discussion; it sits below the article, so reading on leads into it, and the posts
        // related to the announcement follow it.
        discussion={
          isAnnouncement ? (
            <>
              <AnnouncementDiscussion slug={slug} />
              <AnnouncementRelatedPosts slug={slug} />
            </>
          ) : null
        }
      />
      )}
    </PageLayout>
  );
}
