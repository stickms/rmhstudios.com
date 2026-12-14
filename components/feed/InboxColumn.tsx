import { useEffect, useState, type ComponentProps } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { PageTabs } from './PageTabs';
import { useUnreadCount } from '@/hooks/useUnreadCount';
import { useNotificationCount } from '@/hooks/useNotificationCount';
import { MessagesColumn } from './MessagesColumn';
import { GroupChatsColumn } from './GroupChatsColumn';
import { NotificationsColumn } from './NotificationsColumn';
import { dropInboxPage, peekInboxPage, warmInboxTab } from './inbox-warm';
import './inbox.css';

export type InboxTab = 'messages' | 'groups' | 'notifications';

/**
 * Unified Inbox — merges direct Messages, Group chats, and Notifications behind
 * a single tabbed header so they no longer need three separate sidebar entries.
 * Each tab renders its existing column in `embedded` mode (its own header is
 * suppressed in favour of this shared one).
 *
 * The active tab is **controlled by the route**, which mirrors it into `?tab=`.
 * It used to be local state seeded from an `initialTab` prop, and that quietly
 * broke the surfaces that now point here: /notifications redirects to
 * `?tab=notifications`, and arriving from an inbox page that was already
 * mounted changes only the search param — no remount, so a seeded-once state
 * would have stayed on Messages.
 */
export function InboxColumn({
  tab,
  onTabChange,
  initialMessages,
}: {
  tab: InboxTab;
  onTabChange: (next: InboxTab) => void;
  /** Conversations prefetched by the /messages route loader for the Messages tab. */
  initialMessages?: {
    conversations: import('./MessagesColumn').ConversationItem[];
    nextCursor: string | null;
    hasMore: boolean;
  } | null;
}) {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const unreadMessages = useUnreadCount(!!session);
  const { count: unreadNotifications } = useNotificationCount(!!session);
  const queryClient = useQueryClient();
  // A tab's first page warmed by the strip (./inbox-warm.ts), read at the tab change so the column mounts with it and
  // never shows its skeleton, then dropped from the cache once the column has it. A cold tab fetches as it always did.
  const [seed, setSeed] = useState<{ tab: InboxTab; page: unknown }>({ tab, page: undefined });
  if (seed.tab !== tab) setSeed({ tab, page: peekInboxPage(queryClient, tab) });
  const page = seed.tab === tab ? seed.page : undefined;
  useEffect(() => dropInboxPage(queryClient, tab), [queryClient, tab]);

  const tabs: { id: InboxTab; label: string; badge?: number }[] = [
    {
      id: 'messages',
      label: t('inbox-tab-messages', { defaultValue: 'Messages' }),
      badge: unreadMessages,
    },
    { id: 'groups', label: t('inbox-tab-groups', { defaultValue: 'Groups' }) },
    {
      id: 'notifications',
      label: t('inbox-tab-notifications', { defaultValue: 'Notifications' }),
      badge: unreadNotifications,
    },
  ];

  return (
    <div className="lq-inbox flex flex-col">
      {/* No title here: the route wraps this column in `PageLayout`, which owns
          the one h1 for the page (the same header /predictions and /developer
          use). This used to draw its own sticky "Inbox" chrome, which is what
          made the inbox look like a different product from the rest of the site.

          §15.1/§5.45: inbox sections as a unified sheet + flowing-capsule strip,
          standalone below that header (was a flat-pill row inside it). */}
      <PageTabs
        aria-label={t('inbox-sections-label', { defaultValue: 'Inbox sections' })}
        value={tab}
        onChange={(id) => onTabChange(id as InboxTab)}
        prefetch={session ? (id) => warmInboxTab(queryClient, id as InboxTab) : undefined}
        tabs={tabs}
      />

      {/* Active section */}
      <div className="flex-1 min-h-0">
        {tab === 'messages' && (
          <MessagesColumn
            embedded
            initialData={
              (page as NonNullable<ComponentProps<typeof MessagesColumn>>['initialData']) ?? initialMessages
            }
          />
        )}
        {tab === 'groups' && (
          <GroupChatsColumn
            embedded
            initialData={page as NonNullable<ComponentProps<typeof GroupChatsColumn>>['initialData']}
          />
        )}
        {tab === 'notifications' && (
          <NotificationsColumn
            embedded
            initialData={page as NonNullable<ComponentProps<typeof NotificationsColumn>>['initialData']}
          />
        )}
      </div>
    </div>
  );
}
