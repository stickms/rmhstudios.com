/**
 * The inbox tabs' first pages, warmed before a tab is picked so it opens on rows instead of its skeleton.
 *
 * Each column (Messages, Groups, Notifications) keeps its own state and fetches its own first page when it mounts
 * without `initialData`; these queries only hand one over. The tab strip prefetches them (`Tabs`' `prefetch`), and the
 * inbox passes a page to the column when it is fresh, then drops it from the cache once the column has mounted, so a column that marks rows read
 * or loses a conversation is never re-seeded from an older copy.
 */
import type { QueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { listConversationsApi } from '@/lib/messages/messages.contract';
import { listGroupChatsApi } from '@/lib/group-chat/group-chat.contract';
import { listNotificationsApi } from '@/lib/preferences/preferences.contract';

/** How old a warmed page may be and still open its tab. */
const FRESH_MS = 20_000;

const inboxPage = {
  messages: () => ({
    queryKey: ['inbox-first-page', 'messages'] as const,
    queryFn: () => api(listConversationsApi, { query: {}, retries: 0 }),
    staleTime: FRESH_MS,
  }),
  groups: () => ({
    queryKey: ['inbox-first-page', 'groups'] as const,
    queryFn: () => api(listGroupChatsApi, { query: {} }),
    staleTime: FRESH_MS,
  }),
  notifications: () => ({
    queryKey: ['inbox-first-page', 'notifications'] as const,
    queryFn: () => api(listNotificationsApi, { query: {} }),
    staleTime: FRESH_MS,
  }),
};

export type InboxPageTab = keyof typeof inboxPage;
type PageOf<K extends InboxPageTab> = Awaited<ReturnType<ReturnType<(typeof inboxPage)[K]>['queryFn']>>;

/** Warm a tab's first page (the strip calls this on intent, and for its neighbours once the page is idle). */
export function warmInboxTab(queryClient: QueryClient, tab: InboxPageTab): void {
  if (tab === 'messages') void queryClient.prefetchQuery(inboxPage.messages());
  else if (tab === 'groups') void queryClient.prefetchQuery(inboxPage.groups());
  else void queryClient.prefetchQuery(inboxPage.notifications());
}

/** A warmed first page for `tab` if it is fresh, else `undefined`. Read only: {@link dropInboxPage} spends it. */
export function peekInboxPage<K extends InboxPageTab>(queryClient: QueryClient, tab: K): PageOf<K> | undefined {
  const { queryKey } = inboxPage[tab]();
  const state = queryClient.getQueryState(queryKey);
  const data = queryClient.getQueryData(queryKey) as PageOf<K> | undefined;
  if (!state || data === undefined || Date.now() - state.dataUpdatedAt > FRESH_MS) return undefined;
  return data;
}

/** Drop `tab`'s warmed page once its column has it, so a later visit never opens on that older copy. */
export function dropInboxPage(queryClient: QueryClient, tab: InboxPageTab): void {
  queryClient.removeQueries({ queryKey: inboxPage[tab]().queryKey, exact: true });
}
