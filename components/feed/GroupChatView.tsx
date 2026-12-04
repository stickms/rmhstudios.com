import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { Spine } from '@/components/ui/spine';
import './conversation/conversation.css';
import { Button } from '@/components/ui/button';
import { ARRIVE, useArrival, useArrivingKeys } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { GifPicker } from './GifPickerLazy';
import { ReactionMenu } from '@/components/shared/ReactionMenu';
import { useItemReactionTrigger } from '@/lib/emoji/use-reaction-trigger';
import { ChatPinnedBar } from '@/components/chat-plus/ChatPinnedBar';
import { ChatPlusHost } from '@/components/chat-plus/ChatPlusHost';
import { useChatMeta, useChatTheme, useExpiring } from '@/components/chat-plus/hooks';
import { GroupComposerBar } from './group-chat/GroupComposerBar';
import { GroupHeader } from './group-chat/GroupHeader';
import { GroupComposerPending } from './group-chat/GroupComposerPending';
import { ConversationThreadSkeleton } from './conversation/ThreadSkeleton';
import { GroupMessageRow } from './group-chat/GroupMessageRow';
import { PendingMedia } from './group-chat/PendingMedia';
import { PollComposer } from './group-chat/PollComposer';
import { useGroupComposer } from './group-chat/useGroupComposer';
import { useGroupMessageActions } from './group-chat/useGroupMessageActions';
import { useGroupThread } from './group-chat/useGroupThread';
import { NoGlobe } from '@/components/shell/NoGlobe';

export function GroupChatView({ id, currentUserId }: { id: string; currentUserId: string }) {
  const { t } = useTranslation('feed');
  // P04 — per-chat extras (see components/chat-plus).
  const chatRef = useMemo(() => ({ kind: 'group' as const, id }), [id]);
  const chatTheme = useChatTheme(chatRef);
  const { data: chatMeta } = useChatMeta(chatRef);
  const pinnedIds = useMemo(
    () => new Set((chatMeta?.pins ?? []).map((p) => p.messageId)),
    [chatMeta?.pins],
  );

  // Outside-press dismissal, Escape, focus return, the roving arrow keys and the
  // close animation all live in AnchoredMenu now (it portals to <body>, so the
  // attach menu is not measured inside the page frame's stacking context).
  const thread = useGroupThread(id, currentUserId, chatRef);
  const { group, loading, notFound, appendMessages } = thread;
  const composer = useGroupComposer({ id, chatRef, appendMessages });
  const [reactionMenu, setReactionMenu] = useState<{
    x: number;
    y: number;
    messageId: string;
  } | null>(null);
  const reactionTriggerFor = useItemReactionTrigger((x, y, messageId) =>
    setReactionMenu({ x, y, messageId }),
  );
  const { toggleReaction, vote, leave } = useGroupMessageActions({
    id,
    currentUserId,
    setMessages: thread.setMessages,
    patchMessage: thread.patchMessage,
  });
  const shownMessages = useExpiring(thread.messages);
  // Steel M9: the group replaces its skeleton; a message from someone else that arrives live, or an older page, fades
  // in. Your own sends do not (they are optimistic rows).
  const arrival = useArrival(!loading);
  const isNew = useArrivingKeys(loading ? [] : shownMessages.map((m) => m.id));
  // s07-05: `/groups/<id>#group-message-<id>` (a mention notification, "Your mentions") scrolls to that message once the
  // thread has loaded. The view holds one page and has no older page to fetch, so a message outside it gets a note.
  const { t: tm } = useTranslation('group-mentions');
  const [olderNote, setOlderNote] = useState(false);
  useEffect(() => {
    if (loading || typeof window === 'undefined') return;
    const target = /^#(group-message-[\w-]+)$/.exec(window.location.hash)?.[1];
    if (!target) return;
    const el = document.getElementById(target);
    if (el) {
      el.scrollIntoView({ block: 'center' });
      setOlderNote(false);
    } else setOlderNote(true);
    // Once per load of this group: later appends must not pull the viewer back.
  }, [loading, id]);

  // The column's frame is there from the first frame: the header (back link and actions real, the name waiting), the
  // fixed-height thread with message placeholders at its foot, and the composer holding its place.
  if (loading) {
    return (
      <div className="conversation" style={chatTheme.rootStyle}>
        <NoGlobe />
        <GroupHeader
          group={null}
          chatRef={chatRef}
          currentUserId={currentUserId}
          onLeave={leave}
          onChanged={thread.reloadGroup}
        />
        <div className="conversation__thread" style={chatTheme.wallpaper}>
          <ConversationThreadSkeleton label={t('loading-messages', { defaultValue: 'Loading messages…' })} />
        </div>
        <GroupComposerPending />
      </div>
    );
  }
  if (notFound || !group) {
    return (
      <div className={cn('flex flex-col items-center gap-3 px-4 pt-4 pb-12 text-center', arrival)}>
        <p className="font-medium text-site-text">
          {t('group-not-found', { defaultValue: 'Group not found' })}
        </p>
        <Link to="/messages" search={{ tab: 'groups' }}>
          <Button variant="default">
            {t('back-to-groups', { defaultValue: 'Back to groups' })}
          </Button>
        </Link>
      </div>
    );
  }

  return (
    <div className={cn('conversation', arrival)} style={chatTheme.rootStyle}>
      <NoGlobe />
      <GroupHeader
        group={group}
        chatRef={chatRef}
        currentUserId={currentUserId}
        onLeave={leave}
        onChanged={thread.reloadGroup}
      />
      <ChatPinnedBar
        chat={chatRef}
        viewerId={currentUserId}
        names={Object.fromEntries(group.members.map((mem) => [mem.id, mem.name || mem.handle]))}
      />

      <div
        ref={thread.scrollRef}
        onScroll={thread.handleScroll}
        className="conversation__thread"
        style={chatTheme.wallpaper}
      >
        {olderNote && (
          <p role="status" className="t-meta border-b border-site-border px-4 py-2">
            {tm('message-older', {
              defaultValue: 'The message you opened is older than the messages shown here.',
            })}
          </p>
        )}
        <Spine>
          {shownMessages.map((m, i) => (
            <GroupMessageRow
              key={m.id}
              className={isNew(m.id) && m.sender.id !== currentUserId ? ARRIVE : undefined}
              message={m}
              group={group}
              chatRef={chatRef}
              groupId={id}
              currentUserId={currentUserId}
              prevMessage={i > 0 ? (shownMessages[i - 1] ?? null) : null}
              pinned={pinnedIds.has(m.id)}
              reactionTriggerFor={reactionTriggerFor}
              onVote={vote}
              onToggleReaction={toggleReaction}
            />
          ))}
        </Spine>
      </div>

      {/* GIF picker */}
      {composer.showGifPicker && (
        <div className="border-t border-site-border p-2">
          <GifPicker
            onSelect={({ url, description }) => {
              composer.setGifUrl(url);
              composer.setGifAlt(description);
              composer.setShowGifPicker(false);
            }}
            onClose={() => composer.setShowGifPicker(false)}
          />
        </div>
      )}

      {/* Poll composer */}
      {composer.pollDraft && (
        <PollComposer
          draft={composer.pollDraft}
          onChange={composer.setPollDraft}
          onCancel={() => composer.setPollDraft(null)}
        />
      )}

      {/* Pending media preview */}
      {(composer.imageUrls.length > 0 || composer.gifUrl) && (
        <PendingMedia
          imageUrls={composer.imageUrls}
          imageAlts={composer.imageAlts.alts}
          missingAlts={composer.imageAlts.missing}
          onSetAlt={composer.imageAlts.setAlt}
          gifUrl={composer.gifUrl}
          gifAlt={composer.gifAlt}
          onGifAltChange={composer.setGifAlt}
          onRemoveImage={(url) => composer.setImageUrls((prev) => prev.filter((u) => u !== url))}
          onRemoveGif={() => {
            composer.setGifUrl(null);
            composer.setGifAlt('');
          }}
        />
      )}

      <GroupComposerBar
        composer={composer}
        group={group}
        chatRef={chatRef}
        appendMessages={appendMessages}
        currentUserId={currentUserId}
      />

      <ChatPlusHost viewerId={currentUserId} />

      {reactionMenu && (
        <ReactionMenu
          x={reactionMenu.x}
          y={reactionMenu.y}
          onSelect={(emoji) => toggleReaction(reactionMenu.messageId, emoji)}
          onClose={() => setReactionMenu(null)}
        />
      )}
    </div>
  );
}
