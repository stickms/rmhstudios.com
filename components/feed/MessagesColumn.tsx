import { lazy, Suspense, useEffect, useState, useRef, useCallback } from 'react';
import { useDebouncedCallback } from '@/hooks/useDebouncedCallback';
import { useTranslation } from 'react-i18next';
import { CheckCheck, FolderCog, Moon, MoreHorizontal, Pin, Search, SquarePen } from 'lucide-react';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { MenuItem } from '@/components/ui/menu';
import { Switch } from '@/components/ui/switch';
import { useIdleReady } from '@/hooks/useIdleReady';
import { useChatFolders } from '@/components/chat-plus/folders-hooks';
import { Spinner } from '@/components/ui/spinner';
import { Skeleton } from '@/components/ui/skeleton';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { InboxRowSkeletons } from './InboxRowSkeleton';
import { ARRIVE, useArrival, useArrivingKeys } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { SearchField } from '@/components/ui/search-field';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { InboxAvatar } from '@/components/feed/InboxAvatar';
import { Link, useNavigate } from '@tanstack/react-router';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { subscribeMessageStream } from '@/hooks/useUnreadCount';
import { toast } from '@/lib/toast';
import { ChatFolderBar } from '@/components/chat-plus/ChatFolderBar';
import { SavedMessagesRow } from '@/components/chat-plus/SavedMessagesRow';
import { RequestsEntry } from '@/components/messages/RequestsEntry';
import { AwayMessageDialog } from '@/components/messages/AwayMessageDialog';
import { AutoRepliedMark, AwayInboxLine } from '@/components/messages/AwayLine';
import { useAwayQuery } from '@/components/messages/useAway';
import { SavedMessagesLabel } from '@/components/chat-plus/MessageBadges';
import { AutomatedBadge } from '@/components/feed/AutomatedBadge';
import { ScheduledClock, useScheduledChatIds } from '@/components/messages/ScheduledClock';
import { api } from '@/lib/contract/client';
import { searchUsersApi } from '@/lib/discovery/explore.contract';
import { HttpError, serverError } from '@/lib/http';
import {
  listConversationsApi,
  markAllMessagesReadApi,
  searchConversationsApi,
  sendMessageApi,
} from '@/lib/messages/messages.contract';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

import { CONVERSATION_PINS_CHANGED_EVENT } from '@/lib/messages/pins';

import { Handle } from '@/components/ui/handle';
import { ListRow } from '@/components/ui/list-row';

const ManageFoldersDialog = lazy(() => import('@/components/chat-plus/ManageFoldersDialog'));
export interface ConversationItem {
  id: string;
  otherUser: {
    id: string;
    name: string | null;
    image: string | null;
    username: string | null;
    isBot?: boolean;
  };
  lastMessage: {
    id: string;
    content: string;
    senderId: string;
    read: boolean;
    createdAt: string;
    gifUrl?: string | null;
    imageUrls?: string[];
  } | null;
  unreadCount: number;
  lastMessageAt: string;
  matchSnippet?: string | null;
  /** s14-12: pinned to the top by the member. Absent on search results. */
  pinned?: boolean;
  /** s14-12: a mute is in force, or only mentions notify. Absent on search results. */
  muted?: boolean;
}

export function MessagesColumn({
  embedded = false,
  initialData,
}: {
  embedded?: boolean;
  /** First page of conversations prefetched by the route loader; `null`when signed out. */
  initialData?: {
    conversations: ConversationItem[];
    nextCursor: string | null;
    hasMore: boolean;
  } | null;
} = {}) { const fmt = useLocaleFormat(); 
  const [conversations, setConversations] = useState<ConversationItem[]>(
    initialData?.conversations ?? [],
  );
  const [loading, setLoading] = useState(!initialData);
  const [cursor, setCursor] = useState<string | null>(initialData?.nextCursor ?? null);
  const [hasMore, setHasMore] = useState(initialData?.hasMore ?? true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [markingAll, setMarkingAll] = useState(false);
  const [newChatOpen, setNewChatOpen] = useState(false);
  const [query, setQuery] = useState('');
  // M1: 'all' | 'unread' | a folder id — filtered server-side.
  const [folder, setFolder] = useState('all');
  const foldersIdle = useIdleReady();
  const { data: folderList } = useChatFolders(foldersIdle);
  const moreRef = useRef<HTMLButtonElement>(null);
  const [moreOpen, setMoreOpen] = useState(false);
  const [managingFolders, setManagingFolders] = useState(false);
  const folderRef = useRef(folder);
  folderRef.current = folder;
  const [searchResults, setSearchResults] = useState<ConversationItem[]>([]);
  const [searching, setSearching] = useState(false);
  const sentinelRef = useRef<HTMLDivElement>(null);
  // Seeded from the route loader → treat the first page as already fetched.
  const initialFetched = useRef(initialData != null);

  const { t } = useTranslation('feed');
  const { data: session, isPending: sessionPending } = useSession();
  const navigate = useNavigate();
  // Steel M9: the inbox and search results replace their skeleton rows; rows that join the list later (the next page, a
  // new conversation) fade one by one. While a folder loads the keys are empty, so its first page is a new baseline.
  const listArrival = useArrival(!loading);
  const searchArrival = useArrival(!searching);
  const isNew = useArrivingKeys(loading ? [] : conversations.map((c) => c.id));
  const scheduledChats = useScheduledChatIds(!!session);
  const awayQuery = useAwayQuery(!!session);
  const [awayOpen, setAwayOpen] = useState(false);
  const autoReplied = new Set(awayQuery.data?.autoRepliedChatIds ?? []);

  const fetchConversations = useCallback(
    async (isInitial = false) => {
      if (!isInitial && loadingMore) return;
      if (!isInitial) setLoadingMore(true);

      try {
        const data = await api(listConversationsApi, {
          query: {
            cursor: cursor && !isInitial ? cursor : undefined,
            filter: folderRef.current === 'unread' ? 'unread' : undefined,
            folder:
              folderRef.current !== 'unread' && folderRef.current !== 'all'
                ? folderRef.current
                : undefined,
          },
          retries: 0,
        });

        if (isInitial) {
          setConversations(data.conversations);
        } else {
          setConversations((prev) => [...prev, ...data.conversations]);
        }
        setCursor(data.nextCursor);
        setHasMore(data.hasMore);
      } catch (error) {
        // A non-2xx answer used to return quietly; only transport failures log.
        if (!(error instanceof HttpError)) console.error('Fetch conversations error:', error);
      } finally {
        setLoading(false);
        setLoadingMore(false);
      }
    },
    [cursor, loadingMore],
  );

  const markAllAsRead = useCallback(async () => {
    if (markingAll) return;
    setMarkingAll(true);
    // Optimistically clear unread badges.
    setConversations((prev) => prev.map((c) => (c.unreadCount > 0 ? { ...c, unreadCount: 0 } : c)));
    try {
      await api(markAllMessagesReadApi);
    } catch (error) {
      // A non-2xx answer rolls back by refetching the authoritative list; only transport failures log.
      if (!(error instanceof HttpError)) console.error('Mark all as read error:', error);
      fetchConversations(true);
    } finally {
      setMarkingAll(false);
    }
  }, [markingAll, fetchConversations]);

  // Switching folder tabs refetches page one of that folder's list.
  const fetchRef = useRef(fetchConversations);
  fetchRef.current = fetchConversations;
  const firstFolderRun = useRef(true);
  useEffect(() => {
    if (firstFolderRun.current) {
      firstFolderRun.current = false;
      return;
    }
    setLoading(true);
    setHasMore(true);
    void fetchRef.current(true);
  }, [folder]);

  useEffect(() => {
    if (!initialFetched.current && session) {
      initialFetched.current = true;
      fetchConversations(true);
    }
  }, [session, fetchConversations]);

  // Debounced conversation/message search.
  const searchConversations = useDebouncedCallback(async (q: string) => {
    try {
      const res = await api(searchConversationsApi, { query: { q } });
      setSearchResults(res.conversations);
    } catch {
      /* ignore */
    } finally {
      setSearching(false);
    }
  }, 250);
  useEffect(() => {
    const q = query.trim();
    if (!q) {
      searchConversations.cancel();
      setSearchResults([]);
      setSearching(false);
      return;
    }
    setSearching(true);
    searchConversations(q);
    return searchConversations.cancel;
  }, [query, searchConversations]);

  // Real-time conversation-list updates ride the ONE shared message stream
  // (see hooks/useUnreadCount) instead of this view opening its own EventSource.
  useEffect(() => {
    if (!session) return;
    return subscribeMessageStream((type, data) => {
      if (type === 'new-message') {
        const msg = data as {
          id: string;
          conversationId: string;
          content: string;
          senderId: string;
          read: boolean;
          createdAt: string;
          gifUrl?: string | null;
          imageUrls?: string[];
        };
        setConversations((prev) => {
          const idx = prev.findIndex((c) => c.id === msg.conversationId);
          if (idx === -1) {
            // New conversation we don't have yet — refetch
            fetchConversations(true);
            return prev;
          }
          const updated = [...prev];
          const conv = { ...updated[idx] };
          conv.lastMessage = {
            id: msg.id,
            content: msg.content,
            senderId: msg.senderId,
            read: msg.read,
            createdAt: msg.createdAt,
            gifUrl: msg.gifUrl,
            imageUrls: msg.imageUrls,
          };
          conv.lastMessageAt = msg.createdAt;
          // Increment unread if the message is from the other user
          if (msg.senderId !== session.user.id) {
            conv.unreadCount += 1;
          }
          // A pinned row stays where it is; any other moves to the top of the unpinned rows (s14-12).
          if (conv.pinned) {
            updated[idx] = conv;
            return updated;
          }
          updated.splice(idx, 1);
          const firstUnpinned = updated.findIndex((c) => !c.pinned);
          updated.splice(firstUnpinned === -1 ? updated.length : firstUnpinned, 0, conv);
          return updated;
        });
      } else if (type === 'unread') {
        const c = (data as { count?: number }).count;
        // If unread count dropped (e.g. opened a chat), refetch to sync
        if (typeof c === 'number' && c === 0) {
          setConversations((prev) => {
            if (prev.some((cv) => cv.unreadCount > 0)) {
              fetchConversations(true);
            }
            return prev;
          });
        }
      }
    });
  }, [session, fetchConversations]);

  // A pin changed in the open conversation's header: fetch page one again so the order is the server's.
  useEffect(() => {
    if (!session) return;
    const onPinsChanged = () => void fetchRef.current(true);
    window.addEventListener(CONVERSATION_PINS_CHANGED_EVENT, onPinsChanged);
    return () => window.removeEventListener(CONVERSATION_PINS_CHANGED_EVENT, onPinsChanged);
  }, [session]);

  // Infinite scroll
  const observerCallback = useCallback(
    (entries: IntersectionObserverEntry[]) => {
      if (entries[0].isIntersecting && hasMore && !loadingMore) {
        fetchConversations();
      }
    },
    [hasMore, loadingMore, fetchConversations],
  );

  useEffect(() => {
    const sentinel = sentinelRef.current;
    if (!sentinel) return;
    const observer = new IntersectionObserver(observerCallback, { rootMargin: '200px' });
    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [observerCallback]);

  const formatTime = (dateStr: string) => {
    const d = new Date(dateStr);
    const now = new Date();
    const diffMs = now.getTime() - d.getTime();
    const diffMins = Math.floor(diffMs / 60000);
    const diffHours = Math.floor(diffMs / 3600000);
    const diffDays = Math.floor(diffMs / 86400000);

    if (diffMins < 1) return t('time-now', { defaultValue: 'now' });
    if (diffMins < 60) return t('time-minutes', { count: diffMins, defaultValue: '{{count}}m' });
    if (diffHours < 24) return t('time-hours', { count: diffHours, defaultValue: '{{count}}h' });
    if (diffDays < 7) return t('time-days', { count: diffDays, defaultValue: '{{count}}d' });
    return fmt.date(d, { month: 'short', day: 'numeric' });
  };

  // While the session is still resolving on the client, the inbox's rows hold their place: the sign-in prompt is only
  // for a visitor the session knows is signed out (it used to flash for everyone on a cold load).
  if (!session && sessionPending) {
    return <InboxRowSkeletons kind="conversation" label={t('loading-conversations', { defaultValue: 'Loading conversations…' })} />;
  }

  if (!session) {
    return (
      <EmptyState
        title={t('sign-in-to-view-messages', { defaultValue: 'Sign in to view messages' })}
        description={t('login-required-message', {
          defaultValue: 'You need to be logged in to send and receive messages.',
        })}
        action={
          <Button asChild>
            <Link to="/login" search={{ callbackURL: undefined }}>
              {t('sign-in', { defaultValue: 'Sign in' })}
            </Link>
          </Button>
        }
      />
    );
  }

  const hasUnread = conversations.some((c) => c.unreadCount > 0);
  const hasFolders = (folderList?.length ?? 0) > 0;

  return (
    <div className="flex flex-col">
      {/* One row (Meniscus, inbox): the search capsule, Unread as one switch (as Notifications has it), and one "…" for
          New chat, Mark all as read, the away message and folders. With folders of their own, the reader also gets
          the folder tabs under it (ChatFolderBar), where Unread is a tab, so the switch steps aside. No primary here. */}
      <div className="lq-inbox-bar">
        <SearchField
          containerClassName="lq-inbox-bar__search"
          value={query}
          onValueChange={setQuery}
          placeholder={t('search-messages-placeholder', {
            defaultValue: 'Search people or chats…',
          })}
          aria-label={t('search-messages', { defaultValue: 'Search messages' })}
        />
        {hasFolders ? null : (
          <label className="lq-notif-bar__unread">
            <Switch
              checked={folder === 'unread'}
              onCheckedChange={(checked) => setFolder(checked ? 'unread' : 'all')}
            />
            {t('folder-unread', { ns: 'f-messaging', defaultValue: 'Unread' })}
          </label>
        )}
        <Button
          ref={moreRef}
          variant="ghost"
          size="icon"
          aria-label={t('inbox-more', { defaultValue: 'More inbox actions' })}
          aria-haspopup="menu"
          aria-expanded={moreOpen}
          onClick={() => setMoreOpen((v) => !v)}
        >
          <MoreHorizontal aria-hidden />
        </Button>
        <AnchoredMenu
          open={moreOpen}
          onClose={() => setMoreOpen(false)}
          anchorRef={moreRef}
          label={t('inbox-more', { defaultValue: 'More inbox actions' })}
          className="w-64"
        >
          <MenuItem
            icon={SquarePen}
            onSelect={() => {
              setMoreOpen(false);
              setNewChatOpen(true);
            }}
          >
            {t('new-chat', { defaultValue: 'New chat' })}
          </MenuItem>
          <MenuItem
            icon={CheckCheck}
            disabled={!hasUnread || markingAll}
            onSelect={() => {
              setMoreOpen(false);
              void markAllAsRead();
            }}
          >
            {t('mark-all-as-read', { defaultValue: 'Mark all as read' })}
          </MenuItem>
          {!awayQuery.data?.away && (
            <MenuItem
              icon={Moon}
              onSelect={() => {
                setMoreOpen(false);
                setAwayOpen(true);
              }}
            >
              {t('set-away-message', { ns: 'away-message', defaultValue: 'Set an away message' })}
            </MenuItem>
          )}
          <MenuItem
            icon={FolderCog}
            onSelect={() => {
              setMoreOpen(false);
              setManagingFolders(true);
            }}
          >
            {t('folders-manage', { ns: 'f-messaging', defaultValue: 'Manage folders' })}
          </MenuItem>
        </AnchoredMenu>
        {managingFolders && (
          <Suspense fallback={null}>
            <ManageFoldersDialog onClose={() => setManagingFolders(false)} />
          </Suspense>
        )}
      </div>
      <AwayInboxLine onEdit={() => setAwayOpen(true)} />
      {awayOpen && (
        <AwayMessageDialog
          open={awayOpen}
          onOpenChange={setAwayOpen}
          current={awayQuery.data?.away ?? null}
        />
      )}
      <ChatFolderBar value={folder} onChange={setFolder} bare />

      {query.trim() ? (
        searching ? (
          <InboxRowSkeletons
            kind="conversation"
            count={3}
            label={t('searching', { defaultValue: 'Searching...' })}
          />
        ) : searchResults.length === 0 ? (
          <p className={cn('t-body py-8 text-site-text-muted', searchArrival)}>
            {t('no-search-results', { defaultValue: 'No people or messages match your search.' })}
          </p>
        ) : (
          <div className={searchArrival}>
            {searchResults.map((conv) => (
              <ConversationRow
                key={conv.id}
                conv={conv}
                hasScheduled={scheduledChats.has(conv.id)}
                autoReplied={autoReplied.has(conv.id)}
                currentUserId={session.user.id}
                t={t}
                formatTime={formatTime}
              />
            ))}
          </div>
        )
      ) : (
        <>
          {/* Requests and Saved Messages (M2) head the All folder whatever the list holds, so they stay put while it
              loads and are there in an empty inbox. */}
          {folder === 'all' && (
            <div>
              <RequestsEntry />
              <SavedMessagesRow />
            </div>
          )}
          {loading ? (
            <InboxRowSkeletons
              kind="conversation"
              label={t('loading-conversations', { defaultValue: 'Loading conversations…' })}
            />
          ) : conversations.length === 0 && folder !== 'all' ? (
        <p className={cn('t-body py-8 text-site-text-muted', listArrival)}>
          {t('no-messages-yet', { defaultValue: 'No messages yet' })}
        </p>
      ) : conversations.length === 0 ? (
          <EmptyState
            className={listArrival}
            title={t('no-messages-yet', { defaultValue: 'No messages yet' })}
            description={t('no-messages-hint', {
              defaultValue: 'Start a new chat, or message someone from their profile page.',
            })}
            action={
              <Button onClick={() => setNewChatOpen(true)}>
                {t('new-chat', { defaultValue: 'New chat' })}
              </Button>
            }
          />
      ) : (
        <>
          <div className={listArrival}>
            {conversations.map((conv) => (
              <ConversationRow
                key={conv.id}
                className={isNew(conv.id) ? ARRIVE : undefined}
                conv={conv}
                hasScheduled={scheduledChats.has(conv.id)}
                autoReplied={autoReplied.has(conv.id)}
                currentUserId={session.user.id}
                t={t}
                formatTime={formatTime}
              />
            ))}
          </div>

          {loadingMore && (
            <InboxRowSkeletons
              kind="conversation"
              count={2}
              label={t('loading-more-conversations', { defaultValue: 'Loading more conversations…' })}
            />
          )}

          {!hasMore && conversations.length > 0 && (
            <p className="t-meta py-6">
              {t('no-more-conversations', { defaultValue: 'No more conversations' })}
            </p>
          )}

          <div ref={sentinelRef} className="h-1" />
        </>
      )}
        </>
      )}

      {newChatOpen && (
        <NewChatDialog
          onClose={() => setNewChatOpen(false)}
          onStarted={(conversationId) => {
            setNewChatOpen(false);
            navigate({ to: `/messages/${conversationId}` as string });
          }}
          t={t}
        />
      )}
    </div>
  );
}

type TFn = ReturnType<typeof useTranslation>['t'];

function ConversationRow({
  conv,
  hasScheduled,
  autoReplied,
  currentUserId,
  t,
  formatTime,
  className,
}: {
  conv: ConversationItem;
  hasScheduled: boolean;
  autoReplied: boolean;
  currentUserId: string;
  t: TFn;
  formatTime: (s: string) => string;
  className?: string | undefined;
}) {
  // Member text (a snippet or the last message) is isolated in <bdi> in the preview line; the "You:" prefix and the
  // GIF/Photo labels are site text and keep the interface direction.
  const previewMember = conv.matchSnippet?.trim()
    ? conv.matchSnippet
    : conv.lastMessage?.content?.trim()
      ? conv.lastMessage.content
      : '';
  const previewPrefix =
    !conv.matchSnippet?.trim() && previewMember && conv.lastMessage?.senderId === currentUserId
      ? `${t('you-prefix', { defaultValue: 'You:' })} `
      : '';
  const preview = previewMember
    ? previewMember
    : conv.lastMessage?.gifUrl
        ? t('sent-a-gif', { defaultValue: 'GIF' })
        : conv.lastMessage?.imageUrls && conv.lastMessage.imageUrls.length > 0
          ? t('sent-a-photo', { defaultValue: 'Photo' })
          : '';

  const unread = conv.unreadCount > 0;
  const isSelf = conv.otherUser.id === currentUserId;
  return (
    <div className={cn('rule-row row-hover py-3.5', className)}>
      <Link
        to={`/messages/${conv.id}` as string}
        className="flex items-start gap-3 after:absolute after:inset-x-0 after:-inset-y-px after:content-['']"
      >
        <InboxAvatar person={conv.otherUser} />
        <div className="min-w-0 flex-1">
          <div className="flex items-baseline justify-between gap-3">
            <div className="flex min-w-0 items-baseline gap-2">
              <span
                className={`t-body truncate text-site-text ${unread ? 'font-semibold' : 'font-medium'}`}
              >
                {isSelf ? (
                  <SavedMessagesLabel />
                ) : (
                  <bdi>{conv.otherUser.name || t('unknown-user', { defaultValue: 'Unknown' })}</bdi>
                )}
              </span>
              {conv.otherUser.username && !isSelf && (
                <span className="t-meta truncate" dir="ltr">
                  <Handle handle={conv.otherUser.username} />
                </span>
              )}
              {conv.otherUser.isBot && <AutomatedBadge />}
            </div>
            <div className="flex shrink-0 items-baseline gap-2">
              {conv.pinned && (
                <Pin
                  className="size-3 self-center text-site-text-muted"
                  role="img"
                  aria-label={t('pinned', { ns: 'pinned-conversations', defaultValue: 'Pinned' })}
                />
              )}
              {conv.muted && (
                <span className="t-meta">{t('muted', { ns: 'pinned-conversations', defaultValue: 'Muted' })}</span>
              )}
              {hasScheduled && <ScheduledClock />}
              {autoReplied && <AutoRepliedMark />}
              {conv.lastMessage && (
                <span className="t-meta">{formatTime(conv.lastMessage.createdAt)}</span>
              )}
              {unread && (
                <span className="t-meta font-semibold text-site-danger">
                  {conv.unreadCount > 99 ? '99+' : conv.unreadCount}
                </span>
              )}
            </div>
          </div>
          {preview && (
            <p
              // `auto`: the preview keeps its own direction, so an English line on an Arabic page is cut at its true
              // end (it then sits at its own start, as a person's words do in the thread).
              dir="auto"
              className={`t-body mt-0.5 truncate ${unread ? 'font-semibold text-site-text' : 'text-site-text-muted'}`}
            >
              {previewMember ? (
                <>
                  {previewPrefix}
                  <bdi>{previewMember}</bdi>
                </>
              ) : (
                preview
              )}
            </p>
          )}
        </div>
      </Link>
    </div>
  );
}

interface SearchUser {
  id: string;
  name: string | null;
  image: string | null;
  username?: string | null;
  handle?: string | null;
}

function NewChatDialog({
  onClose,
  onStarted,
  t,
}: {
  onClose: () => void;
  onStarted: (conversationId: string) => void;
  t: TFn;
}) {
  const [q, setQ] = useState('');
  const [users, setUsers] = useState<SearchUser[]>([]);
  const [loading, setLoading] = useState(false);
  const [starting, setStarting] = useState<string | null>(null);

  const searchUsers = useDebouncedCallback(async (term: string) => {
    try {
      const res = await api(searchUsersApi, { query: { q: term } });
      setUsers(res.users);
    } catch {
      // typeahead: keep the previous results
    } finally {
      setLoading(false);
    }
  }, 250);
  useEffect(() => {
    const term = q.trim();
    if (!term) {
      searchUsers.cancel();
      setUsers([]);
      return;
    }
    setLoading(true);
    searchUsers(term);
    return searchUsers.cancel;
  }, [q, searchUsers]);

  const start = async (userId: string) => {
    setStarting(userId);
    try {
      const data = await api(sendMessageApi, { body: { recipientId: userId } });
      if (data.conversationId) onStarted(data.conversationId);
      else toast.error(t('could-not-start-chat', { defaultValue: 'Could not start chat' }));
    } catch (err) {
      toast.error(
        serverError(err) || t('could-not-start-chat', { defaultValue: 'Could not start chat' }),
      );
    } finally {
      setStarting(null);
    }
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t('new-chat-title', { defaultValue: 'Start a new chat' })}</DialogTitle>
        </DialogHeader>
        <div className="relative">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted" />
          <input aria-label={t('field-search-people', { defaultValue: 'Search people' })}
            autoFocus
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t('search-people-placeholder', { defaultValue: 'Search people…' })}
            dir="auto"
            className="surface-field border w-full rounded-site-sm py-2 pl-9 pr-3 text-sm text-site-text placeholder:text-site-text-muted focus:border-site-accent focus:outline-none"
          />
        </div>
        <div className="max-h-[50vh] overflow-y-auto">
          {/* A typeahead: the people already listed stay while the next term is looked up; only the first lookup draws
              placeholder rows, in ListRow's own size (a 36px avatar beside a name and a handle). */}
          {loading && users.length === 0 ? (
            <div aria-busy="true">
              <LoadingStatus label={t('searching', { defaultValue: 'Searching...' })} />
              {['45%', '35%', '50%'].map((w) => (
                <div key={w} className="flex min-h-11 items-center gap-3 py-2" aria-hidden>
                  <Skeleton className="size-9 shrink-0 rounded-full" />
                  <div className="min-w-0 flex-1">
                    <div className="flex h-5 items-center">
                      <Skeleton className="h-3.5" style={{ inlineSize: w }} />
                    </div>
                    <div className="flex h-4 items-center">
                      <Skeleton className="h-3 w-[30%]" />
                    </div>
                  </div>
                </div>
              ))}
            </div>
          ) : users.length === 0 ? (
            <p className="py-8 text-center text-sm text-site-text-muted">
              {q.trim()
                ? t('no-people-found', { defaultValue: 'No people found.' })
                : t('type-to-search-people', { defaultValue: 'Type a name to search.' })}
            </p>
          ) : (
            <ul className="flex flex-col" aria-busy={loading || undefined}>
              {users.map((u) => (
                <li key={u.id}>
                  <ListRow className="items-center gap-3" disabled={starting === u.id} onClick={() => start(u.id)}>
                    <UserAvatar
                      src={u.image ?? undefined}
                      alt={u.name ?? ''}
                      size={36}
                      fallbackName={u.name ?? undefined}
                      className="rounded-full"
                    />
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-sm font-medium text-site-text">
                        <bdi>
                          {u.name ??
                            (u.handle
                              ? `@${u.handle}`
                              : t('unknown-user', { defaultValue: 'Unknown' }))}
                        </bdi>
                      </p>
                      {(u.username || u.handle) && (
                        <p className="truncate text-xs text-site-text-muted">
                          <Handle handle={u.username ?? u.handle} />
                        </p>
                      )}
                    </div>
                    {starting === u.id && <Spinner size={16} />}
                  </ListRow>
                </li>
              ))}
            </ul>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
