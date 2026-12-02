import { useState, useEffect, useRef, lazy, Suspense } from 'react';
import { useSession } from '@/components/Providers';
import { Link } from '@tanstack/react-router';
import { useReconsider } from '@/components/safety/use-reconsider';
import { PostMenuTrigger } from './PostMenuTrigger';
import {
  Heart,
  Trash2,
  Repeat,
  Repeat2,
  MessageCircle,
  BadgeCheck,
  ShieldCheck,
  ShieldAlert,
  Languages,
  Pin,
  PinOff,
  Image as ImageIcon,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { MAX_COMMENT_LENGTH } from '@/lib/rmhark-limits';
import { RMHarkContent } from './RMHarkContent';
import ChatMediaEmbed, {
  stripEmbedUrls,
  extractMediaEmbeds,
} from '@/components/shared/ChatMediaEmbed';
import { GifPicker } from '@/components/feed/GifPickerLazy';
import { EngagementListModal } from './EngagementListModal';
import { UserAvatar } from './UserAvatar';
import { AIGenerateButton } from './AIGenerateButton';
import { MentionTextarea } from './MentionTextarea';
import { EmojiPickerButton } from '@/components/shared/EmojiPickerButton';
import { useEmojiInsert } from '@/lib/emoji/use-emoji-insert';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { MenuItem } from '@/components/ui/menu';
import { useFreshUser } from '@/stores/userDisplayStore';
import { cn, relativeTimeShort } from '@/lib/utils';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { useTranslation } from 'react-i18next';
import { useLocaleStore } from '@/stores/localeStore';
import { LOCALE_TO_LANGUAGE_NAME } from '@/lib/i18n/config';
import { useOptimisticAction } from '@/hooks/useOptimisticAction';
import { useSignInPrompt } from '@/hooks/useSignInPrompt';
import { formatCount } from './format-count';
import { Spine, SpineItem } from '@/components/ui/spine';
import { flattenReplies, type FlatReply } from './post-detail/post-detail-state';
import type { ReactionSummary } from '@/lib/social/reactions';
import { reactToCommentApi } from '@/lib/social/comment-reaction.contract';
import { applyReactionToggle } from '@/lib/social/reactions';
import { ReactionMenu } from '@/components/shared/ReactionMenu';
import { ReactionChips } from '@/components/shared/ReactionChips';
import { useReactionTrigger } from '@/lib/emoji/use-reaction-trigger';
import { HideReplyMenuItem, HiddenRepliesGroup } from './HiddenReplies';
import { SupporterMark } from './SupporterMark';

const ModerateContentDialog = lazy(() =>
  import('@/components/moderation/moderation-ui').then((m) => ({ default: m.ModerateContentDialog })),
);
import {
  viewCommentApi,
  likeCommentApi,
  repostCommentApi,
  deleteCommentApi,
} from '@/lib/feed/rmhark-actions.contract';
import { AI_TIMEOUT_MS, api } from '@/lib/contract/client';
import { translateCommentApi } from '@/lib/ai/ai.contract';

import { createCommentApi } from '@/lib/feed/rmhark-actions.contract';
import { useSanctionRefusal } from '@/components/communities/useSanctionRefusal';
import { pinReplyApi, unpinReplyApi } from '@/lib/feed/conversation-controls.contract';
import { ARRIVE } from '@/components/ui/arrive';
import { toast } from '@/lib/toast';
import { isolateText } from '@/lib/i18n/user-text';
export interface Comment {
  id: string;
  content: string;
  createdAt: string;
  userId: string;
  user: {
    id: string;
    name: string;
    image: string | null;
    username: string | null;
    handle?: string | null;
    isVerified?: boolean;
    isAdmin?: boolean;
  };
  likeCount?: number;
  repostCount?: number;
  viewCount?: number;
  liked?: boolean;
  reposted?: boolean;
  replies?: Comment[];
  deletedAt?: string | null;
  deletedByAdmin?: boolean;
  /** X2: the post's author folded this reply under "Hidden replies". */
  hidden?: boolean;
  /** Grouped-by-emoji reaction summary (server-side via `groupReactions`). */
  reactions?: ReactionSummary[];
  /** Present (and `true`) only when the post's author is viewing and this replier is their active supporter. */
  supporter?: true;
  /** Client-only: optimistic comment awaiting its server round-trip. */
  pending?: boolean;
}

interface SessionUser {
  id?: string;
  name?: string | null;
  image?: string | null;
}

interface CommentItemProps {
  comment: Comment;
  postId: string;
  sessionUser?: SessionUser | null;
  onReplyAdded?: (parentId: string, reply: Comment) => void;
  onCommentRemoved?: (commentId: string) => void;
  /**
   * 0 for a reply to the post, which owns the one nested spine of everything under it; 1 for a row on that spine
   * (Steel P2: replies to a reply are one level, indented 8px, never deeper).
   */
  depth?: number;
  /** Set on a row below the first level of that nested spine: whom it answers (it is not indented a third time). */
  replyingTo?: string | null;
  /** The post author's id — only they get the hide/unhide reply control (X2). */
  postAuthorId?: string;
  /** Called after the author hides/unhides a reply so the page can regroup it. */
  onHiddenChange?: (commentId: string, hidden: boolean) => void;
  /** The reply the post's author pinned; this row is labelled when it is the one. */
  pinnedReplyId?: string | null;
  /** Called after the author pins this reply (its id) or unpins it (null). */
  onPinnedChange?: (replyId: string | null) => void;
}

export function CommentItem({
  comment,
  postId,
  sessionUser,
  onReplyAdded,
  onCommentRemoved,
  depth = 0,
  replyingTo = null,
  postAuthorId,
  onHiddenChange,
  pinnedReplyId,
  onPinnedChange,
}: CommentItemProps) {
  const { t } = useTranslation('feed');
  const { t: ts } = useTranslation('conversation-controls');
  const confirm = useConfirm();
  const locale = useLocaleStore((s) => s.locale);
  const freshCommentUser = useFreshUser(comment.user) ?? comment.user;
  const [replyOpen, setReplyOpen] = useState(false);
  const [replyContent, setReplyContent] = useState('');
  const [showGifPicker, setShowGifPicker] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const replyRef = useRef<HTMLTextAreaElement>(null);
  const insertEmoji = useEmojiInsert(replyRef, replyContent, setReplyContent);
  const remaining = MAX_COMMENT_LENGTH - replyContent.length;

  const [liked, setLiked] = useState(comment.liked ?? false);
  const [likeCount, setLikeCount] = useState(comment.likeCount ?? 0);
  const [reposted, setReposted] = useState(comment.reposted ?? false);
  const [repostCount, setRepostCount] = useState(comment.repostCount ?? 0);
  const [viewCount, setViewCount] = useState(comment.viewCount ?? 0);
  const { run: runLike } = useOptimisticAction();
  const { run: runRepost } = useOptimisticAction();
  const { run: runReaction } = useOptimisticAction();
  const promptSignIn = useSignInPrompt();
  const [reactions, setReactions] = useState<ReactionSummary[]>(comment.reactions ?? []);
  const [reactionMenu, setReactionMenu] = useState<{ x: number; y: number } | null>(null);
  const reactionTrigger = useReactionTrigger((x, y) => setReactionMenu({ x, y }));
  const viewTracked = useRef(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [engagementModal, setEngagementModal] = useState<'likes' | 'reposts' | null>(null);
  const [translatedText, setTranslatedText] = useState<string | null>(null);
  const [showTranslated, setShowTranslated] = useState(false);
  const [translating, setTranslating] = useState(false);
  const menuBtnRef = useRef<HTMLButtonElement>(null);

  // When the site language changes, drop any cached translation so the next
  //"Translate"click re-translates into the newly selected language.
  useEffect(() => {
    setTranslatedText(null);
    setShowTranslated(false);
  }, [locale]);

  const handleTranslate = async () => {
    setMenuOpen(false);
    if (translatedText) {
      setShowTranslated((s) => !s);
      return;
    }
    const to = LOCALE_TO_LANGUAGE_NAME[locale];
    setTranslating(true);
    try {
      const data = await api(translateCommentApi, {
        params: { commentId: comment.id },
        query: { to },
        timeoutMs: AI_TIMEOUT_MS,
      });
      if (data.text) {
        setTranslatedText(data.text);
        setShowTranslated(true);
      }
    } catch {
      // A failed translation leaves the comment as it was; there is nothing to report.
    } finally {
      setTranslating(false);
    }
  };

  // The row owning the nested spine flattens everything under it onto that one spine.
  const { visible: visibleReplies, hidden: hiddenReplies } = flattenReplies(comment);
  const hasReplies = visibleReplies.length + hiddenReplies.length > 0;

  const isAuthor = sessionUser?.id === comment.userId;
  const { data: session } = useSession();
  const isSiteAdmin = !!(session?.user as { isAdmin?: boolean } | undefined)?.isAdmin;
  const [moderateOpen, setModerateOpen] = useState(false);
  const [moderateMounted, setModerateMounted] = useState(false);

  // Outside-press dismissal, Escape, focus return, the roving arrow keys and the
  // close animation all live in AnchoredMenu now. This file used to carry its own
  // outside-click listener — and, because the panel was an in-place
  // `absolute top-full … z-50`, it was measured inside the page frame's stacking
  // context (pinned at z-index 1), so a comment near the top of the column had its
  // menu painted UNDER the top bar. AnchoredMenu portals to <body>.

  // Track view
  useEffect(() => {
    if (viewTracked.current) return;
    viewTracked.current = true;
    api(viewCommentApi, { params: { id: postId, commentId: comment.id } })
      .then(() => setViewCount((v) => v + 1))
      .catch(() => {});
  }, [postId, comment.id]);

  const toggleLike = () => {
    if (!sessionUser) {
      promptSignIn(t('like-reply-sign-in', { defaultValue: 'Sign in to like replies.' }));
      return;
    }
    const wasLiked = liked;
    const prevCount = likeCount;
    runLike({
      apply: () => {
        setLiked(!wasLiked);
        setLikeCount((c) => c + (wasLiked ? -1 : 1));
      },
      rollback: () => {
        setLiked(wasLiked);
        setLikeCount(prevCount);
      },
      commit: () => api(likeCommentApi, { params: { id: postId, commentId: comment.id } }),
    });
  };

  const toggleRepost = () => {
    if (!sessionUser) {
      promptSignIn(t('rermhark-reply-sign-in', { defaultValue: 'Sign in to reRMHark replies.' }));
      return;
    }
    const wasReposted = reposted;
    const prevCount = repostCount;
    runRepost({
      apply: () => {
        setReposted(!wasReposted);
        setRepostCount((c) => c + (wasReposted ? -1 : 1));
      },
      rollback: () => {
        setReposted(wasReposted);
        setRepostCount(prevCount);
      },
      commit: () => api(repostCommentApi, { params: { id: postId, commentId: comment.id } }),
    });
  };

  const toggleReaction = async (emoji: string) => {
    if (!sessionUser) {
      promptSignIn(t('react-sign-in', { defaultValue: 'Sign in to react.' }));
      return;
    }
    const prev = reactions;
    await runReaction({
      apply: () => setReactions(applyReactionToggle(prev, emoji)),
      rollback: () => setReactions(prev),
      commit: () => api(reactToCommentApi, { params: { commentId: comment.id }, body: { emoji } }),
    });
  };

  const handleDelete = async () => {
    if (
      !(await confirm({
        title: t('delete-reply-confirm', { defaultValue: 'Delete this reply?' }),
        danger: true,
      }))
    )
      return;
    try {
      await api(deleteCommentApi, { params: { id: postId, commentId: comment.id } });
      onCommentRemoved?.(comment.id);
    } catch (error) {
      console.error('Delete comment error:', error);
    }
  };

  const renderReply = ({ comment: reply, replyingTo: to }: FlatReply) => (
    <CommentItem
      key={reply.id}
      comment={reply}
      postId={postId}
      sessionUser={sessionUser}
      onReplyAdded={onReplyAdded}
      onCommentRemoved={onCommentRemoved}
      postAuthorId={postAuthorId}
      onHiddenChange={onHiddenChange}
      depth={1}
      replyingTo={to}
    />
  );

  const reconsider = useReconsider();
  const sanctionRefusalText = useSanctionRefusal();
  const handleSubmitReply = async () => {
    if (!replyContent.trim() || submitting) return;
    setSubmitting(true);
    try {
      const newReply = await reconsider((confirmReconsider) =>
        api(createCommentApi, {
          params: { id: postId },
          body: {
            content: replyContent.trim(),
            parentId: comment.id,
            confirmReconsider,
          },
        }),
      );
      if (!newReply) return;
      onReplyAdded?.(comment.id, newReply as Comment);
      setReplyContent('');
      setReplyOpen(false);
    } catch (error) {
      const refused = sanctionRefusalText(error);
      if (refused) toast.error(refused);
      else console.error('Reply error:', error);
    } finally {
      setSubmitting(false);
    }
  };

  const pinnedHere =
    !!pinnedReplyId && pinnedReplyId === comment.id && !comment.deletedAt && !comment.hidden;
  const togglePinned = async () => {
    try {
      const next = pinnedHere
        ? await api(unpinReplyApi, { params: { id: postId } })
        : await api(pinReplyApi, { params: { id: postId }, body: { commentId: comment.id } });
      onPinnedChange?.(next.pinnedReplyId);
      toast.success(
        pinnedHere
          ? ts('toast-unpinned', { defaultValue: 'Reply unpinned.' })
          : ts('toast-pinned', { defaultValue: 'Reply pinned to the top.' }),
      );
    } catch {
      toast.error(ts('error-pin', { defaultValue: 'Could not update the pinned reply.' }));
    }
  };

  const displayName = freshCommentUser.name || t('unknown-user', { defaultValue: 'Unknown' });

  return (
    // A reply is a spine item (Steel section 10, Post and replies): one dot, no card. The replies under it are ONE nested
    // spine inside this row, indented 8px (P2), flattened however deep they were written.
    <SpineItem as="article" {...(comment.deletedAt || comment.pending ? {} : reactionTrigger)}>
      {pinnedHere && (
        <p className="t-meta mb-2 flex items-center gap-1">
          <Pin className="size-3 shrink-0" aria-hidden />
          {ts('pinned-label', { defaultValue: 'Pinned by the author' })}
        </p>
      )}
      <div className="flex items-center gap-2.5">
        <UserAvatar user={freshCommentUser} size="sm" />
        <div className="min-w-0">
          <Link
            to={`/u/${freshCommentUser.handle || freshCommentUser.id}` as string}
            className="t-body flex items-center gap-1 font-semibold text-site-text hover:underline"
          >
            <bdi className="truncate">{displayName}</bdi>
            {freshCommentUser.isVerified && (
              <>
                <BadgeCheck className="size-3.5 shrink-0" aria-hidden />
                <span className="sr-only">{t('verified', { defaultValue: 'Verified' })}</span>
              </>
            )}
            {freshCommentUser.isAdmin && (
              <>
                <ShieldCheck className="size-3.5 shrink-0" aria-hidden />
                <span className="sr-only">{t('admin-title', { defaultValue: 'Admin' })}</span>
              </>
            )}
          </Link>
          <span className="t-meta block truncate">
            {freshCommentUser.handle ? <bdi>{`@${freshCommentUser.handle}`}</bdi> : null}
            {freshCommentUser.handle ? ' · ' : ''}
            <RelativeTime date={comment.createdAt} format={relativeTimeShort} />
            {comment.supporter ? <SupporterMark /> : null}
          </span>
        </div>
      </div>

      {replyingTo && (
        <p className="t-meta mt-2">
          {t('replying-to', { handle: isolateText(replyingTo), defaultValue: 'Replying to {{handle}}' })}
        </p>
      )}

      {/* Content */}
      <RMHarkContent
        text={stripEmbedUrls(comment.content)}
        className="t-post mt-2 whitespace-pre-wrap break-words"
      />
      {extractMediaEmbeds(comment.content).length > 0 && (
        <ChatMediaEmbed content={comment.content} themePrefix="site" />
      )}
      {showTranslated && translatedText && (
        <p
          className={cn(
            't-body mt-2 border-s-2 border-site-border ps-3 whitespace-pre-wrap break-words',
            ARRIVE,
          )}
        >
          {translatedText}
        </p>
      )}

      {!comment.deletedAt && !comment.pending && (
        <ReactionChips reactions={reactions} onToggle={toggleReaction} className="mt-2" />
      )}

      {/* K8 (as amended 2026-11-13): an icon and its count; the three dots open the menu. "On" is ink, never a colour. */}
      {!comment.deletedAt && (
        <div className="feed-actions">
          <button
            type="button"
            onClick={toggleLike}
            aria-pressed={liked}
            data-on={liked ? '' : undefined}
            className="feed-action"
            title={t('like', { defaultValue: 'Like' })}
          >
            <Heart className="feed-action__icon" data-fill="" aria-hidden />
            <span className="sr-only">{t('like', { defaultValue: 'Like' })}</span>
            {formatCount(likeCount) && (
              <span className="feed-action__count">{formatCount(likeCount)}</span>
            )}
          </button>
          <button
            type="button"
            onClick={toggleRepost}
            aria-pressed={reposted}
            data-on={reposted ? '' : undefined}
            className="feed-action"
            title={t('action-repost', { defaultValue: 'Repost' })}
          >
            <Repeat2 className="feed-action__icon" aria-hidden />
            <span className="sr-only">{t('action-repost', { defaultValue: 'Repost' })}</span>
            {formatCount(repostCount) && (
              <span className="feed-action__count">{formatCount(repostCount)}</span>
            )}
          </button>
          {sessionUser && (
            <button
              type="button"
              onClick={() => setReplyOpen((v) => !v)}
              aria-expanded={replyOpen}
              className="feed-action"
              title={t('reply', { defaultValue: 'Reply' })}
            >
              <MessageCircle className="feed-action__icon" aria-hidden />
              <span className="sr-only">{t('reply', { defaultValue: 'Reply' })}</span>
            </button>
          )}
          <div className="relative">
            <PostMenuTrigger
              ref={menuBtnRef}
              label={t('more-options', { defaultValue: 'More options' })}
              open={menuOpen}
              onClick={() => setMenuOpen((v) => !v)}
            />
            <AnchoredMenu
              open={menuOpen}
              onClose={() => setMenuOpen(false)}
              anchorRef={menuBtnRef}
              label={t('more-options', { defaultValue: 'More options' })}
              className="w-52"
            >
              <MenuItem
                icon={Heart}
                onSelect={() => {
                  setMenuOpen(false);
                  setEngagementModal('likes');
                }}
              >
                {t('liked-by', { defaultValue: 'Liked by' })}
              </MenuItem>
              <MenuItem
                icon={Repeat}
                onSelect={() => {
                  setMenuOpen(false);
                  setEngagementModal('reposts');
                }}
              >
                {t('rermarkd-by', { defaultValue: "reRMHark'd by" })}
              </MenuItem>
              {comment.content.length > 8 && (
                <MenuItem icon={Languages} disabled={translating} onSelect={handleTranslate}>
                  {translating
                    ? t('translating', { defaultValue: 'Translating…' })
                    : translatedText
                      ? showTranslated
                        ? t('show-original', { defaultValue: 'Show original' })
                        : t('show-translation', { defaultValue: 'Show translation' })
                      : t('translate', { defaultValue: 'Translate' })}
                </MenuItem>
              )}
              {!!sessionUser?.id && sessionUser.id === postAuthorId && !comment.pending && (
                <HideReplyMenuItem
                  postId={postId}
                  commentId={comment.id}
                  hidden={!!comment.hidden}
                  onChanged={(h) => onHiddenChange?.(comment.id, h)}
                  onDone={() => setMenuOpen(false)}
                />
              )}
              {!!sessionUser?.id &&
                sessionUser.id === postAuthorId &&
                depth === 0 &&
                !comment.pending &&
                !comment.hidden &&
                !comment.deletedAt && (
                  <MenuItem
                    icon={pinnedHere ? PinOff : Pin}
                    onSelect={() => {
                      setMenuOpen(false);
                      void togglePinned();
                    }}
                  >
                    {pinnedHere
                      ? ts('unpin-reply', { defaultValue: 'Unpin reply' })
                      : ts('pin-reply', { defaultValue: 'Pin reply' })}
                  </MenuItem>
                )}
              {isAuthor && (
                <MenuItem
                  icon={Trash2}
                  tone="danger"
                  onSelect={() => {
                    setMenuOpen(false);
                    handleDelete();
                  }}
                >
                  {t('delete', { defaultValue: 'Delete' })}
                </MenuItem>
              )}
              {!isAuthor && isSiteAdmin && (
                <MenuItem
                  icon={ShieldAlert}
                  tone="danger"
                  onSelect={() => {
                    setMenuOpen(false);
                    setModerateMounted(true);
                    setModerateOpen(true);
                  }}
                >
                  {t('moderate-reply', { defaultValue: 'Moderate' })}
                </MenuItem>
              )}
            </AnchoredMenu>
            {moderateMounted && (
              <Suspense fallback={null}>
                <ModerateContentDialog
                  open={moderateOpen}
                  onOpenChange={setModerateOpen}
                  entityType="comment"
                  entityId={comment.id}
                  current={{ content: comment.content }}
                  onDone={(action) => {
                    if (action === 'remove') onCommentRemoved?.(comment.id);
                  }}
                />
              </Suspense>
            )}
          </div>
          {viewCount > 0 && (
            <span className="feed-actions__views t-meta">
              {t('post-views', { n: formatCount(viewCount), count: Number(formatCount(viewCount)), defaultValue_one: '{{n}} view', defaultValue: '{{n}} views' })}
            </span>
          )}
        </div>
      )}

      {/* Inline reply box */}
      {replyOpen && sessionUser && (
        <div className="mt-3 flex gap-2">
          <UserAvatar
            user={{
              id: sessionUser.id || '',
              name: sessionUser.name || null,
              image: sessionUser.image || null,
            }}
            size="xs"
            linkToProfile={false}
          />
          <div className="min-w-0 flex-1">
            <MentionTextarea aria-label={t('field-reply', { defaultValue: 'Your reply' })}
              ref={replyRef}
              autoFocus
              value={replyContent}
              onChange={setReplyContent}
              placeholder={t('reply-placeholder', {
                handle: freshCommentUser.handle || freshCommentUser.name || 'Unknown',
                defaultValue: 'Post your reply...',
              })}
              rows={2}
              maxLength={MAX_COMMENT_LENGTH}
              className="surface-field t-body w-full resize-none px-3 py-2 text-site-text outline-none placeholder:text-site-text-muted"
              onKeyDown={(e) => {
                if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
                  handleSubmitReply();
                }
                if (e.key === 'Escape') {
                  setReplyOpen(false);
                  setReplyContent('');
                  setShowGifPicker(false);
                }
              }}
            />
            <div className="mt-2 flex items-center justify-between">
              <div className="flex items-center gap-3">
                <span
                  className={`t-meta ${remaining <= 20 ? 'font-semibold text-site-danger' : ''}`}
                >
                  {remaining}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    setReplyOpen(false);
                    setReplyContent('');
                    setShowGifPicker(false);
                  }}
                  className="feed-action feed-action--text"
                >
                  {t('cancel', { defaultValue: 'Cancel' })}
                </button>
              </div>
              <div className="flex items-center gap-2">
                <AIGenerateButton
                  request={{
                    mode: 'reply',
                    rmharkId: postId,
                    parentId: comment.id,
                    draft: replyContent,
                  }}
                  onGenerated={(text) => setReplyContent(text)}
                  size="sm"
                  title="Generate a reply with AI"
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  onClick={() => setShowGifPicker((v) => !v)}
                  aria-label={t('add-gif-aria', { defaultValue: 'Add a GIF' })}
                >
                  <ImageIcon className="size-4" aria-hidden />
                </Button>
                <EmojiPickerButton direction="up" onSelect={insertEmoji} />
                <Button
                  variant="default"
                  size="sm"
                  disabled={!replyContent.trim() || remaining < 0 || submitting}
                  onClick={handleSubmitReply}
                >
                  {submitting
                    ? t('posting', { defaultValue: 'Posting…' })
                    : t('reply', { defaultValue: 'Reply' })}
                </Button>
              </div>
            </div>
            {showGifPicker && (
              <GifPicker
                className="mt-2"
                onClose={() => setShowGifPicker(false)}
                onSelect={({ url: u }) => {
                  setReplyContent((c) => (c ? `${c} ${u}` : u));
                  setShowGifPicker(false);
                }}
              />
            )}
          </div>
        </div>
      )}

      {/* The one nested spine: every reply under this one, in order (P2). */}
      {depth === 0 && hasReplies && (
        <Spine>
          {visibleReplies.map(renderReply)}
          <HiddenRepliesGroup count={hiddenReplies.length}>
            {hiddenReplies.map(renderReply)}
          </HiddenRepliesGroup>
        </Spine>
      )}

      {engagementModal && (
        <EngagementListModal
          open={engagementModal !== null}
          onClose={() => setEngagementModal(null)}
          postId={postId}
          commentId={comment.id}
          type={engagementModal}
        />
      )}

      {reactionMenu && (
        <ReactionMenu
          x={reactionMenu.x}
          y={reactionMenu.y}
          onSelect={toggleReaction}
          onClose={() => setReactionMenu(null)}
        />
      )}
    </SpineItem>
  );
}
