import { refusalBody } from '@/lib/errors/codes';
import { restrictionResponse } from '@/lib/moderation/restrictions.server';
import { pageSize } from '@/lib/pagination';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { createRMHarkApi } from '@/lib/feed/compose-assist.contract';
import { getTimelineApi } from '@/lib/feed/feed-reads.contract';
import { prisma } from '@/lib/prisma.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { checkRateLimit } from '@/lib/rate-limit.server';
import { createRMHarkSchema } from '@/lib/rmhark-schema';
import type { FeedItem, FeedFilter } from '@/lib/feed-types';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { feedEventBus } from '@/lib/feed-sse';
import { linkPostHashtags } from '@/lib/tags-extract.server';
import { notifyMentions } from '@/lib/feed/notify-mentions.server';
import { createNotification } from '@/lib/notifications.server';
import { postConversationKey } from '@/lib/feed/conversation-controls.server';
import { grantAchievement, progressAchievement } from '@/lib/achievements/engine.server';
import { getActiveBan } from '@/lib/admin-audit.server';
import { awardXp } from '@/lib/xp/engine.server';
import { progressQuests } from '@/lib/quests/engine.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { mapQuotedOriginal } from '@/lib/feed/quoted-original';
import { getBlockedAuthorIds } from '@/lib/moderation.server';
import { getTimeline, type FeedSurface } from '@/lib/feed/timeline';
import { ownsFeedImageUrl } from '@/lib/storage/keys';
import { publishDueForUser } from '@/lib/scheduled/publish.server';
import { screenNewContent } from '@/lib/moderation/auto-moderate.server';
import { recordLinkDomains } from '@/lib/safety/link-risk.server';
import { lruL1 } from '@/lib/cached.server';
import { altTextViolation } from '@/lib/feed/alt-text.server';
import { prepareCommunityPost } from '@/lib/communities/post-gate.server';
import { HELD_BY, recordModItem } from '@/lib/communities/automod.server';
import { enqueuePostAlert } from '@/lib/communities/post-alerts.server';
import { listFlairs } from '@/lib/communities/flairs.server';
import { normalizeExplanation, quizAnswerOptionId, quizRevealFor, stripQuizAnswer } from '@/lib/feed/quiz-poll';
import { normalizeGifAlt } from '@/lib/feed/gif-alt';
import { normalizeContentWarning, previewTextFor } from '@/lib/feed/content-warning';
import { enqueuePostDiscovery } from '@/lib/discovery/jobs.server';
import { planPostsPlus, recordPostsPlusTx, afterPostsPlus } from '@/lib/posts-plus/compose.server';
import {
  buildTradeSnapshot,
  tradeRefSchema,
  underShareCap,
  type TradeSnapshot,
} from '@/lib/exchange/trade-share.server';
import { ExchangeUnavailableError } from '@/lib/exchange/client.server';

/** Throttle window for the lazy scheduled-post probe on the feed read path. */
const SCHEDULED_PROBE_TTL_MS = 60_000;
// In-process on purpose: a per-user "already probed" throttle flag. Each worker may probe once per window, and a
// Redis round trip would cost more than the scan it avoids.
const scheduledProbeSeen = lruL1('rmharks:scheduled-probe', { maxEntries: 5000 });

export const route = apiRoute('/api/rmharks', {
  GET: implement(getTimelineApi, { auth: 'optional' }, async ({ request, userId }) => {
    const { searchParams } = new URL(request.url);
    const cursor = searchParams.get('cursor');
    const limit = pageSize(searchParams.get('limit'), 20, 50);
    const filter = (searchParams.get('filter') || 'all') as FeedFilter;
    const search = searchParams.get('search');
    const feedParam = searchParams.get('feed');

    // Get current user session (optional, for liked/reposted status)

    // Normal feed browsing stays open and unthrottled. Only the `search` path is
    // gated: it runs a text match over posts and (unlike normal pages) bypasses
    // the anon first-page cache, so an unauthenticated attacker could otherwise
    // use it as a cheap DB-scan amplifier. Require a session and apply a
    // generous per-user limit (does not affect ordinary navigation).
    if (search && search.trim()) {
      if (!userId) {
        return Response.json({ error: 'Sign in to search' }, { status: 401 });
      }
      const { allowed, retryAfter } = await checkRateLimit(userId, {
        limit: 40, // ×4 multiplier ⇒ ~160/min — comfortably above debounced typing
        windowMs: 60_000,
        prefix: 'feed:search',
      });
      if (!allowed) {
        return Response.json(
          { error: 'Searching too fast, please slow down' },
          { status: 429, headers: { 'Retry-After': String(retryAfter) } },
        );
      }
    }

    // Lazily publish any of the viewer's scheduled posts whose time has come,
    // so they appear in the feed without the author visiting the drafts page.
    // Fire-and-forget (not awaited) so it never adds a serial DB round-trip to
    // the hot path: a just-due post surfaces on the next read/SSE tick instead.
    // Only on the first page (no cursor), and throttled per-user so a rapidly
    // refreshing feed doesn't re-run the scheduled_post scan on every request —
    // a newly-due post still surfaces within the throttle window.
    if (userId && !cursor) {
      const probeKey = `scheduled:probe:${userId}`;
      if (!scheduledProbeSeen.get(probeKey)) {
        scheduledProbeSeen.set(probeKey, 1, SCHEDULED_PROBE_TTL_MS);
        void publishDueForUser(userId).catch(() => {});
      }
    }

    // Surface resolution. The Twitter-shaped name is `feed=following|foryou`;
    // we keep back-compat with the legacy `filter=friends` value so older
    // clients (or in-flight requests during a deploy) keep working.
    const surface: FeedSurface =
      feedParam === 'following' || filter === 'friends' ? 'following' : 'foryou';

    const result = await getTimeline({
      userId,
      surface,
      filter,
      cursor,
      limit,
      search,
    });

    return Response.json(result);
  }),
  // `idempotent: true` — this is one of the endpoints the service worker's
  // offline outbox (B10) may queue and replay, and a replayed create without
  // key-based deduplication is a double post. The wrapper reads the body once
  // (to hash it for the key), so validation MUST go through `body:` here: a
  // second `request.json()` inside the handler would throw on a used stream.
  POST: implement(
    createRMHarkApi,
    { body: createRMHarkSchema, verboseValidationErrors: true, idempotent: true },
    async ({ request, session, body: input }) => {
      const ban = await getActiveBan(session.user.id);
      if (ban) {
        return Response.json(
          { error: `Your account is suspended${ban.reason ? `: ${ban.reason}` : ''}` },
          { status: 403 },
        );
      }
      const restricted = await restrictionResponse(session.user.id, 'post');
      if (restricted) return restricted;

      const ip = getClientIp(request);
      const { allowed, retryAfter } = rateLimit(ip, {
        limit: 10,
        windowMs: 60_000,
        prefix: 'rmhark-create',
      });
      if (!allowed) {
        return Response.json(
          { error: 'Too many requests' },
          { status: 429, headers: { 'Retry-After': String(retryAfter) } },
        );
      }

      const {
        content,
        poll,
        gifUrl,
        gifAlt,
        imageUrls,
        imageAlts,
        originalId,
        audience,
        isSensitive,
        contentWarning,
        replyControl,
        unlockPrice,
        communityId,
        isTake,
        codeEmbed,
        vibe,
        trade,
        flairId,
        challengeId,
        ttl,
        seriesId,
      } = input;

      if (imageUrls?.length && !imageUrls.every((u) => ownsFeedImageUrl(u, session.user.id))) {
        return Response.json({ ...refusalBody('MESSAGE_IMAGE_INVALID') }, { status: 400 });
      }

      // RMH Vibes: the pinned page must be ready and the version must be one of its own.
      let vibePin: { pageId: string; versionId: string } | null = null;
      if (vibe) {
        const page = await prisma.vibePage.findUnique({
          where: { slug: vibe.slug },
          select: { id: true, status: true },
        });
        const version =
          page?.status === 'ready'
            ? await prisma.vibePageVersion.findUnique({
                where: { id: vibe.versionId },
                select: { pageId: true },
              })
            : null;
        if (!page || !version || version.pageId !== page.id) {
          return Response.json({ error: 'Vibe not available' }, { status: 400 });
        }
        vibePin = { pageId: page.id, versionId: vibe.versionId };
      }

      // RMexcHange: price the author's own trade now, from their fills, and freeze it (lib/exchange/trade-share.server).
      let tradeSnap: (TradeSnapshot & { userId: string; showAmount: boolean }) | null = null;
      if (trade !== undefined) {
        const parsedTrade = tradeRefSchema.safeParse(trade);
        if (!parsedTrade.success) {
          return Response.json({ error: 'That trade cannot be shared.', code: 'invalid_trade' }, { status: 400 });
        }
        const ref = parsedTrade.data;
        if (!(await underShareCap(session.user.id))) {
          return Response.json(
            { error: 'You have shared a lot of trades this hour. Try again later.' },
            { status: 429, headers: { 'Retry-After': '600' } },
          );
        }
        let built: Awaited<ReturnType<typeof buildTradeSnapshot>>;
        try {
          built = await buildTradeSnapshot(
            session.user.id,
            ref.kind === 'closed'
              ? { kind: 'closed', symbol: ref.symbol, orderId: ref.orderId! }
              : { kind: 'open', symbol: ref.symbol },
          );
        } catch (err) {
          if (err instanceof ExchangeUnavailableError) {
            return Response.json({ error: 'The exchange is unavailable. Try again shortly.' }, { status: 503 });
          }
          throw err;
        }
        if (!built.ok) {
          return Response.json({ error: 'That trade cannot be shared.', code: built.code }, { status: built.status });
        }
        tradeSnap = { ...built.snapshot, userId: session.user.id, showAmount: ref.showAmount };
      }

      // Require-alt-text mode (X12): the author's own setting, enforced here
      // as well as in the composer. Only looked up when the post has images.
      const altError = await altTextViolation(session.user.id, imageUrls, imageAlts, {
        url: gifUrl,
        alt: gifAlt,
      });
      if (altError) {
        return Response.json({ error: altError }, { status: 400 });
      }

      // posts-plus: expiry (X8) and series (X5) fields.
      const planned = await planPostsPlus(session.user.id, {
        ttl,
        seriesId,
        audience,
        communityId,
      });
      if (!planned.plan) {
        return Response.json({ error: planned.error }, { status: 400 });
      }
      const plusPlan = planned.plan;

      // Trim alt text and clamp to the number of images so the two arrays stay
      // index-aligned even if the client sends a longer/whitespace-only list.
      const cleanImageAlts = (imageAlts ?? [])
        .slice(0, imageUrls?.length ?? 0)
        .map((a) => a.trim());

      // Membership, ban/timeout, the community gate (N1 flair, S2 verification, N4 AutoMod, image
      // descriptions) and the challenge window: one shared call, also used by POST /api/v1/posts. The
      // outcome decides below whether the post is refused, held, flagged, or goes straight through.
      let held = false;
      let flagRule: string | null = null;
      let holdRule = 'AutoMod';
      if (communityId) {
        const prepared = await prepareCommunityPost({
          communityId,
          userId: session.user.id,
          content,
          imageUrls,
          imageAlts: cleanImageAlts,
          gifUrl,
          gifAlt,
          flairId,
          challengeId,
          hasPoll: !!poll,
          isQuote: !!originalId,
        });
        if (!prepared.ok) {
          return Response.json(prepared.refusal.body, { status: prepared.refusal.status });
        }
        held = prepared.held;
        holdRule = prepared.holdRule;
        flagRule = prepared.flagRule;
      } else if (flairId || challengeId) {
        return Response.json(
          { error: 'Flair and challenges only apply to community posts' },
          { status: 400 },
        );
      }

      // Validate the quoted post exists (and isn't itself a quote, to avoid chains).
      let quotedOriginalId: string | null = null;
      if (originalId) {
        const orig = await prisma.rMHark.findUnique({
          where: { id: originalId },
          select: {
            id: true,
            deletedAt: true,
            originalId: true,
            userId: true,
            audience: true,
            communityId: true,
          },
        });
        // A quote republishes the quoted post, so it must be readable by the quoter
        // (deleted, audience, blocks, private community): same 400 as a missing post.
        if (!orig || !(await canReadThread(orig, session.user.id))) {
          return Response.json({ ...refusalBody('POST_QUOTED_NOT_FOUND') }, { status: 400 });
        }
        // Quoting a quote quotes the ROOT, so the root is what gets republished,
        // counted and notified: it must be readable by the quoter too (the quote
        // they named may be public while its root is followers-only or private).
        if (orig.originalId) {
          const root = await prisma.rMHark.findUnique({
            where: { id: orig.originalId },
            select: { userId: true, audience: true, communityId: true, deletedAt: true },
          });
          if (!root || !(await canReadThread(root, session.user.id))) {
            return Response.json({ ...refusalBody('POST_QUOTED_NOT_FOUND') }, { status: 400 });
          }
        }
        quotedOriginalId = orig.originalId ?? orig.id; // quote the root, not a quote
      }

      // Captured from the in-transaction user update so the deferred achievements
      // block can read the author's post total without a separate COUNT(*).
      let newPostCount = 0;
      const rmhark = await prisma.$transaction(async (tx) => {
        const created = await tx.rMHark.create({
          data: {
            content: content.trim(),
            gifUrl: gifUrl ?? null,
            gifAlt: normalizeGifAlt(gifUrl, gifAlt),
            imageUrls: imageUrls ?? [],
            imageAlts: cleanImageAlts,
            userId: session.user.id,
            originalId: quotedOriginalId,
            audience: audience ?? 'PUBLIC',
            ...normalizeContentWarning({ isSensitive, contentWarning }),
            replyControl: replyControl ?? 'EVERYONE',
            unlockPrice: unlockPrice && unlockPrice > 0 ? unlockPrice : null,
            communityId: communityId ?? null,
            isTake: isTake ?? false,
            hasEmbed: !!codeEmbed,
            ...(codeEmbed ? { codeEmbed: { create: codeEmbed } } : {}),
            hasVibe: !!vibePin,
            ...(vibePin ? { vibeEmbed: { create: vibePin } } : {}),
            hasTrade: !!tradeSnap,
            ...(tradeSnap ? { tradeShare: { create: tradeSnap } } : {}),
            // An AutoMod hold is a soft-delete marker: invisible everywhere
            // until a mod approves it (see automod.server.ts resolvePost).
            ...(held ? { deletedAt: new Date(), deletedBy: HELD_BY } : {}),
            expiresAt: plusPlan.expiresAt,
            seriesId: plusPlan.seriesId,
          },
          include: {
            user: { select: userDisplaySelect },
          },
        });

        // Extract @hashtags once at write time into the normalized hashtag /
        // post_hashtag tables (indexed lookups for trending + tag feeds) instead
        // of scanning `content` with ILIKE on read. Same tx as the post insert.
        // A held post is counted and hashtag-linked when a mod approves it.
        if (!held) {
          await linkPostHashtags(tx, created.id, created.content, created.createdAt);

          // Maintain the author's denormalized post count atomically with the
          // insert (profile pages read this column instead of COUNT(*)).
          const updatedUser = await tx.user.update({
            where: { id: session.user.id },
            data: { postCount: { increment: 1 } },
            select: { postCount: true },
          });
          newPostCount = updatedUser.postCount;

          // Maintain the community's denormalized post count in the same tx so the
          // community page reads this column instead of COUNT(*) over rmheet.
          if (communityId) {
            await tx.community.update({
              where: { id: communityId },
              data: { postCount: { increment: 1 } },
            });
          }
        }

        if (communityId && flairId) {
          await tx.communityPostFlair.create({ data: { postId: created.id, flairId } });
        }
        if (communityId && challengeId) {
          await tx.communityChallengeEntry.create({
            data: { challengeId, postId: created.id, userId: session.user.id },
          });
        }

        if (quotedOriginalId) {
          await tx.rMHark.update({
            where: { id: quotedOriginalId },
            data: { repostCount: { increment: 1 } },
          });
        }

        await recordPostsPlusTx(tx, created.id, session.user.id, plusPlan);

        if (poll) {
          const madePoll = await tx.rMHarkPoll.create({
            data: {
              rmheetId: created.id,
              question: poll.question.trim(),
              multiSelect: poll.multiSelect,
              ranked: poll.ranked,
              closesAt: poll.durationHours
                ? new Date(Date.now() + poll.durationHours * 60 * 60 * 1000)
                : null,
              options: {
                create: poll.options.map((text, i) => ({
                  text: text.trim(),
                  position: i,
                })),
              },
            },
            include: { options: true },
          });
          // s07-19: a quiz stores its correct option (an id, known only now) and its explanation.
          if (poll.quiz) {
            await tx.rMHarkPoll.update({
              where: { id: madePoll.id },
              data: {
                correctOptionId: quizAnswerOptionId(madePoll.options, poll.correctIndex),
                explanation: normalizeExplanation(poll.explanation),
              },
            });
          }
        }

        return created;
      });

      // AutoMod hold / flag: file the mod-queue entry. A held post stops here —
      // no feed broadcast, mentions, or progression until a mod approves it.
      if (communityId && (held || flagRule)) {
        await recordModItem({
          communityId,
          entityType: 'rmhark',
          entityId: rmhark.id,
          postId: rmhark.id,
          authorId: session.user.id,
          action: held ? 'hold' : 'flag',
          ruleName: held ? holdRule : (flagRule ?? 'AutoMod'),
          snapshot: content.trim() || '(media post)',
        }).catch((e) => console.error('automod queue error:', e));
      }
      if (held) {
        return Response.json(
          {
            held: true,
            id: rmhark.id,
            message:
              'Your post is being held for review by the community moderators. It will appear once approved.',
          },
          { status: 202 },
        );
      }

      // A visible community post: queue the opted-in members' alerts (the fan-out runs in the jobs worker).
      if (communityId) void enqueuePostAlert(rmhark.id);

      // Fire-and-forget AI pre-screen for policy violations. Never blocks or
      // delays the post; only files a report for human review if clearly abusive.
      await recordLinkDomains(rmhark.content);
      if (rmhark.content.trim()) {
        void screenNewContent({
          entityType: 'rmhark',
          entityId: rmhark.id,
          authorId: session.user.id,
          text: rmhark.content,
        });
      }

      // Re-fetch with poll data if poll was created
      let pollData: FeedItem['poll'] | undefined;
      if (poll) {
        const createdPoll = await prisma.rMHarkPoll.findUnique({
          where: { rmheetId: rmhark.id },
          include: {
            options: { orderBy: { position: 'asc' } },
          },
        });
        if (createdPoll) {
          pollData = {
            id: createdPoll.id,
            question: createdPoll.question,
            multiSelect: createdPoll.multiSelect,
            ...(createdPoll.ranked ? { ranked: true as const } : {}),
            // The author just wrote the answer, so the reply to the author carries it (`quizRevealFor`).
            ...quizRevealFor(createdPoll, { viewerId: session.user.id, authorId: session.user.id }, false),
            totalVotes: 0,
            options: createdPoll.options.map((o) => ({
              id: o.id,
              text: o.text,
              voteCount: 0,
            })),
            myVotes: [],
          };
        }
      }

      const item: FeedItem = {
        id: rmhark.id,
        type: 'rmhark',
        createdAt: rmhark.createdAt.toISOString(),
        content: rmhark.content,
        user: resolveUser(rmhark.user),
        likeCount: 0,
        commentCount: 0,
        repostCount: 0,
        viewCount: 0,
        liked: false,
        reposted: false,
        poll: pollData,
        gifUrl: rmhark.gifUrl ?? undefined,
        gifAlt: rmhark.gifAlt ?? undefined,
        imageUrls: rmhark.imageUrls,
        imageAlts: rmhark.imageAlts,
        isSensitive: rmhark.isSensitive,
        contentWarning: rmhark.contentWarning ?? undefined,
        replyControl: rmhark.replyControl,
        isTake: rmhark.isTake || undefined,
        hasEmbed: rmhark.hasEmbed || undefined,
        hasVibe: rmhark.hasVibe || undefined,
        hasTrade: rmhark.hasTrade || undefined,
        seriesId: rmhark.seriesId ?? undefined,
        expiresAt: rmhark.expiresAt?.toISOString(),
        reactions: [],
      };
      if (communityId && flairId) {
        const flair = (await listFlairs(communityId)).find((f) => f.id === flairId);
        if (flair) item.communityFlair = flair;
      }

      // Attach the quoted original so the card renders it inline immediately,
      // through the one quote-card rule (never the original's raw row).
      let broadcastOriginal: FeedItem | undefined;
      if (quotedOriginalId) {
        const orig = await prisma.rMHark.findUnique({
          where: { id: quotedOriginalId },
          select: {
            id: true,
            content: true,
            createdAt: true,
            likeCount: true,
            commentCount: true,
            repostCount: true,
            viewCount: true,
            gifUrl: true,
            gifAlt: true,
            imageUrls: true,
            imageAlts: true,
            unlockPrice: true,
            audience: true,
            isSensitive: true,
            contentWarning: true,
            deletedAt: true,
            deletedByAdmin: true,
            userId: true,
            threadRootId: true,
            communityId: true,
            community: { select: { isPrivate: true } },
            user: { select: userDisplaySelect },
          },
        });
        if (orig) {
          const origUser = resolveUser(orig.user);
          item.original = mapQuotedOriginal(
            orig,
            origUser,
            session.user.id,
            await getBlockedAuthorIds(session.user.id),
          );
          // The live broadcast has no single viewer: it carries the anonymous card.
          broadcastOriginal = mapQuotedOriginal(orig, origUser, null, []);

          // Tell the quoted author. Links to the QUOTE so they see the commentary.
          void createNotification({
            userId: orig.user.id,
            actorId: session.user.id,
            type: 'REPOST',
            entityType: 'rmhark',
            entityId: item.id,
            preview: previewTextFor({ content: content.trim(), contentWarning: rmhark.contentWarning })?.slice(0, 140) || null,
            link: `/u/${item.user?.handle ?? '_'}/post/${item.id}`,
            conversationKey: postConversationKey(orig),
          });
        }
      }

      // Publish to the SSE bus. Only PUBLIC, non-community posts go out on the
      // global channel (every open stream, anonymous included); any other
      // audience reaches the author's own streams only. The stream endpoint
      // targets this to each viewer's follow graph using `authorId`.
      // Paid posts must broadcast a locked teaser — never the unlocked content.
      // A quiz's answer never rides a broadcast: every open stream is somebody who has not voted (s07-19).
      const broadcastBase = {
        ...item,
        original: broadcastOriginal,
        poll: item.poll ? stripQuizAnswer(item.poll) : undefined,
      };
      const broadcastItem =
        unlockPrice && unlockPrice > 0
          ? {
              ...broadcastBase,
              content: '',
              imageUrls: undefined,
              imageAlts: undefined,
              gifUrl: undefined,
              gifAlt: undefined,
              poll: undefined,
              locked: true,
              unlockPrice,
            }
          : broadcastBase;
      feedEventBus.publishCreatedPost(
        {
          type: 'rmhark.created',
          rmharkId: item.id,
          payload: broadcastItem,
          timestamp: item.createdAt,
          authorId: session.user.id,
        },
        { audience: audience ?? 'PUBLIC', communityId: communityId ?? null },
      );

      // Notify mentioned users (persisted MENTION notification + live SSE toast).
      // Best-effort and nothing downstream uses its result, so fire-and-forget:
      // awaiting it put a user lookup + N notification inserts on the 201's path.
      const mentionAuthor = item.user;
      if (mentionAuthor) {
        void notifyMentions({
          content: rmhark.content,
          contentWarning: rmhark.contentWarning,
          author: {
            id: mentionAuthor.id,
            name: mentionAuthor.name ?? null,
            image: mentionAuthor.image ?? null,
            handle: mentionAuthor.handle ?? null,
          },
          postId: item.id,
          entityType: 'rmhark',
          entityId: item.id,
          link: `/u/${mentionAuthor.handle ?? mentionAuthor.id}/post/${item.id}`,
          timestamp: item.createdAt,
        }).catch((err) => console.error('Mention notification error:', err));
      }

      // Achievements + progression (posting milestones, night-owl easter egg, XP,
      // quests) are best-effort and don't shape the response, so run them as a
      // fire-and-forget background task. Awaiting them here added ~6 serial DB
      // round-trips before the 201. The post total comes from the denormalized
      // User.postCount captured in the transaction (no separate COUNT(*)).
      void (async () => {
        try {
          const count = newPostCount;
          await progressAchievement(session.user.id, 'social.first_post', {
            setProgress: count,
          });
          await progressAchievement(session.user.id, 'social.posts_10', { setProgress: count });
          await progressAchievement(session.user.id, 'social.posts_100', {
            setProgress: count,
          });
          const hour = new Date().getHours();
          if (hour >= 2 && hour < 5) await grantAchievement(session.user.id, 'special.night_owl');
          if (poll) await grantAchievement(session.user.id, 'social.first_poll');
          if (originalId) await grantAchievement(session.user.id, 'social.first_quote');
          if (unlockPrice && unlockPrice > 0)
            await grantAchievement(session.user.id, 'creator.first_paid_post');
          // Progression: XP + quests for posting.
          await awardXp(session.user.id, 25);
          await progressQuests(session.user.id, 'post');
        } catch (e) {
          console.error('post achievement error:', e);
        }
      })();

      afterPostsPlus(item.id, session.user.id, plusPlan);
      // Keyword alerts + community watchers: matched by the jobs worker, never inline.
      void enqueuePostDiscovery(item.id);

      return Response.json(item, { status: 201 });
    },
  ),
});
