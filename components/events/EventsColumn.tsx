/**
 * EventsColumn — the Events surface, extracted from the old `/events` route so it
 * can be embedded as a tab inside `/communities`. Unlike the former route (which
 * SSR'd the "upcoming" list via a loader), this column fetches its own data
 * CLIENT-SIDE on mount — so the host page's loader only ever carries the
 * communities directory, not three datasets.
 *
 * The data still flows through the same `loadEvents` server function the route
 * used (kept here so the "My communities" sub-tab keeps calling
 * `listMemberCommunityEvents`, which the public `/api/events` endpoint doesn't
 * expose). TanStack Start compiles `.handler` into a typed RPC stub on the
 * client, so `@/lib/events.server` / `@/lib/auth` never reach the browser bundle.
 */

import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CalendarDays, Plus } from 'lucide-react';
import { ColumnHeader } from '@/components/feed/ColumnHeader';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useSession } from '@/components/Providers';
import { EventCard } from '@/components/events/EventCard';
import { EventComposer } from '@/components/events/EventComposer';
import { Tabs, type TabItem } from '@/components/ui/tabs';
import { auth } from '@/lib/auth';
import { listEvents, listMemberCommunityEvents, type EventDTO } from '@/lib/events.server';
import { useArrival } from '@/components/ui/arrive';
import { useStableListMotion } from '@/hooks/useStableListMotion';

type EventTab = 'upcoming' | 'communities' | 'mine';

// One server function powering every sub-tab. On the client, TanStack Start
// turns this into an RPC — the handler body (and its server-only imports) is
// stripped from the browser bundle.
const loadEvents = createServerFn({ method: 'GET' })
  .validator((tab: EventTab): EventTab =>
    tab === 'communities' || tab === 'mine' ? tab : 'upcoming',
  )
  .handler(async ({ data: tab }): Promise<{ events: EventDTO[]; signedIn: boolean }> => {
    const request = getRequest();
    const session = await auth.api.getSession({ headers: request.headers }).catch(() => null);
    const userId = session?.user.id ?? null;
    let events: EventDTO[];
    if (tab === 'mine') events = userId ? await listEvents({ scope: 'mine', userId }) : [];
    else if (tab === 'communities') events = userId ? await listMemberCommunityEvents(userId) : [];
    else events = await listEvents({ scope: 'upcoming', userId });
    return { events, signedIn: !!session };
  });

type EventsPage = { events: EventDTO[]; signedIn: boolean };
const NO_EVENTS: EventDTO[] = [];

/** One sub-tab's events, cached so a switch back draws at once and the strips can warm a tab before it is picked. */
export const eventsQuery = (tab: EventTab, signedIn: boolean) => ({
  queryKey: ['events', 'column', tab, signedIn] as const,
  queryFn: (): Promise<EventsPage> => loadEvents({ data: tab }),
  staleTime: 30_000,
  retry: 1,
});

export function EventsColumn({ embedded = false }: { embedded?: boolean }) {
  const { t } = useTranslation('site');
  const { data: session } = useSession();
  const signedIn = !!session;

  const [tab, setTab] = useState<EventTab>('upcoming');
  const queryClient = useQueryClient();
  const query = useQuery(eventsQuery(tab, signedIn));
  const events = query.data?.events ?? NO_EVENTS;
  const loading = query.data === undefined && !query.isError;
  const [composerOpen, setComposerOpen] = useState(false);
  const enteringEvents = useStableListMotion(
    events.map((event) => event.id),
    { skipFirstAddition: true },
  );
  // Steel M9: each tab's events replace the spinner with a fade.
  const arrival = useArrival(!loading);

  const tabs: TabItem[] = [
    {
      id: 'upcoming',
      label: t('events-tab-upcoming', { defaultValue: 'Upcoming' }),
    },
    {
      id: 'communities',
      label: t('events-tab-communities', { defaultValue: 'My communities' }),
    },
    { id: 'mine', label: t('events-tab-mine', { defaultValue: "RSVP'd" }) },
  ];

  const needsSignIn = !signedIn && (tab === 'communities' || tab === 'mine');

  const onCreated = (event: EventDTO) => {
    queryClient.setQueryData<EventsPage>(eventsQuery(tab, signedIn).queryKey, (prev) =>
      prev ? { ...prev, events: [event, ...prev.events.filter((e) => e.id !== event.id)] } : prev,
    );
  };

  return (
    <div className="pb-12">
      <ColumnHeader
        // Embedded on /communities the page title + tab sheet already name this
        // surface, so the column's own title would be a second copy of it.
        icon={embedded ? undefined : CalendarDays}
        title={embedded ? undefined : t('events-heading', { defaultValue: 'Events' })}
        sticky={!embedded}
        actions={
          <>
            <Button asChild size="sm" variant="ghost">
              <Link to="/calendar">
                <CalendarDays aria-hidden /> {t('events-calendar-link', { defaultValue: 'Calendar' })}
              </Link>
            </Button>
            {signedIn && (
              <Button size="sm" variant="default" onClick={() => setComposerOpen(true)}>
                <Plus aria-hidden /> {t('new-button', { defaultValue: 'New' })}
              </Button>
            )}
          </>
        }
      />

      <div className="px-3 py-3">
        <Tabs
          tabs={tabs}
          value={tab}
          onChange={(id) => setTab(id as EventTab)}
          prefetch={(id) => void queryClient.prefetchQuery(eventsQuery(id as EventTab, signedIn))}
          idBase="events"
          aria-label={t('events-filters', { defaultValue: 'Event filters' })}
        />
      </div>

      <div role="tabpanel" id={`events-panel-${tab}`} aria-labelledby={`events-tab-${tab}`}>
        {loading && (
          // Four event cards in the card's shape (badge, title, host, time and place lines, description, the RSVP row),
          // in the list's own two-column grid, instead of a spinner.
          <ul aria-busy="true" className="grid grid-cols-1 gap-3 p-3 sm:grid-cols-2">
            {[0, 1, 2, 3].map((i) => (
              <li key={i} aria-hidden className="flex flex-col gap-3 py-4">
                <div className="min-w-0">
                  <Skeleton className="h-5 w-20" />
                  <div className="mt-2 flex h-6 items-center">
                    <Skeleton className={i % 2 ? 'h-4 w-40' : 'h-4 w-56'} />
                  </div>
                  <SkeletonText variant="t-meta" widths={['8rem']} className="mt-1" />
                  <div className="mt-1 flex h-5 items-center">
                    <Skeleton className="h-3.5 w-44" />
                  </div>
                </div>
                <SkeletonText variant="t-body" lines={2} widths={['100%', '60%']} />
                <div className="mt-1 flex items-center justify-between gap-3">
                  <Skeleton className="h-3.5 w-24" />
                  <Skeleton className="h-9 w-24 pointer-coarse:h-11" />
                </div>
              </li>
            ))}
          </ul>
        )}
        {!loading && (
          <div className={arrival}>
            {needsSignIn ? (
              <SignedOutPrompt
                icon={CalendarDays}
                callbackURL="/communities?tab=events"
                title={t('sign-in-to-see-events', { defaultValue: 'Sign in to see your events' })}
                actionLabel={t('sign-in', { defaultValue: 'Sign in' })}
              />
            ) : events.length === 0 ? (
              <EmptyState
                icon={CalendarDays}
                description={
                  tab === 'mine'
                    ? t('no-rsvp-events', {
                        defaultValue: "You haven't RSVP'd to any upcoming events yet.",
                      })
                    : tab === 'communities'
                      ? t('no-community-events', {
                          defaultValue: 'No upcoming events in your communities.',
                        })
                      : t('no-upcoming-events', {
                          defaultValue: 'No upcoming events yet — create the first one!',
                        })
                }
              />
            ) : (
              <ul className="grid grid-cols-1 gap-3 p-3 sm:grid-cols-2">
                {events.map((event) => (
                  <EventCard
                    key={event.id}
                    event={event}
                    className={enteringEvents.has(event.id) ? 'arrive' : undefined}
                  />
                ))}
              </ul>
            )}
          </div>
        )}
      </div>

      {signedIn && (
        <EventComposer open={composerOpen} onOpenChange={setComposerOpen} onCreated={onCreated} />
      )}
    </div>
  );
}
