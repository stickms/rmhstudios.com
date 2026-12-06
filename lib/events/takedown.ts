/**
 * A moderator's takedown of an event or an event update (s17-16).
 *
 * A report of type `event` or `event-update` that a moderator resolves with "remove content" stamps `moderatedAt` on the
 * row. A stamped event is treated as not found by every reader: the community tab, `/calendar`, the calendar feed, the
 * digest, the grid, the developer API, reminders and update notices. Two people still reach it: its host, who sees their
 * own event page with "Removed by a moderator" (`getEvent`), and an admin in the admin tools. RSVPs are left where they
 * are, so a removal review that clears the stamp brings the event back with everyone who was coming.
 *
 * A stamped update is hidden from everyone, its host included, like one its author deleted. Its author learns of it from
 * the removal notice and their removals list (`removedItemTitles` names it), where they can ask for a review.
 *
 * `EVENT_TAKEDOWN_READ_PATHS` names every server path that reads the event or the update table and applies the rule,
 * and `EVENT_TAKEDOWN_EXEMPT` the ones that may skip it, each with its reason. It is built on the readers sprint 17
 * feature 10 already classifies (`PRIVATE_EVENT_READ_PATHS`, `PRIVATE_EVENT_EXEMPT`): `__tests__/takedown-readers.test.ts`
 * derives the readers from the source (the event table through `readsEventTable`, the update table through
 * `readsEventUpdateTable`), fails on a file in neither list and on a listed file that does not apply the rule. The scan,
 * not these lists, is the authority.
 */
import type { Prisma } from '@prisma/client';
import { PRIVATE_EVENT_EXEMPT, withoutComments } from '@/lib/events/private-readers';

/** The `where` of an event a reader may show: not taken down. Spread it into every list or lookup of events. */
export const eventVisibleWhere = { moderatedAt: null } satisfies Prisma.EventWhereInput;

/** The `where` of an update a reader may show: not taken down. (A host's own delete is `deletedAt`, separate.) */
export const updateVisibleWhere = { moderatedAt: null } satisfies Prisma.EventUpdateWhereInput;

/** Whether a row carries a moderator's stamp. */
export function isTakenDown(row: { moderatedAt: Date | null }): boolean {
  return row.moderatedAt !== null;
}

/** The report types this feature adds, and the model each one is stamped on. */
export const EVENT_REPORT_TYPES = ['event', 'event-update'] as const;
export type EventReportType = (typeof EVENT_REPORT_TYPES)[number];

/** Path -> how it applies the takedown. */
export const EVENT_TAKEDOWN_READ_PATHS: Readonly<Record<string, string>> = {
  'lib/events.server.ts':
    'canViewEvent refuses a stamped row; every list reads liveMemberEventWhere (eventVisibleWhere); getEvent answers only the host; updateEvent and cancelEvent refuse a removed event; the reminder job returns early for a stamped event.',
  'lib/events/updates.server.ts':
    'Reading and notifying go through canViewEvent and updateVisibleWhere; the fan-out job and postUpdate stop on a stamped event.',
  'lib/calendar/my-events.server.ts':
    'The one `inWindow` filter (RSVPs, poll events, invited events) and the office-hours read carry eventVisibleWhere.',
  'lib/calendar/feed.server.ts': 'The opt-in slot lists carry eventVisibleWhere.',
  'lib/schedule/grid.server.ts': 'The public grid read carries eventVisibleWhere.',
  'lib/competitive/game-night.server.ts': 'The game-night list carries eventVisibleWhere.',
  'lib/digest/assemble.server.ts': 'The upcoming-events read filters the event relation with eventVisibleWhere.',
  'lib/api/v1/events.server.ts':
    'visible() refuses a stamped row before it leaves (canViewEvent), the update list reads updateVisibleWhere, and the scans carry eventVisibleWhere.',
  'app/routes/api/events/$id/ics.ts': 'Calls canViewEvent, which refuses a stamped row: the .ics answers 404.',
  'lib/moderation/event-reports.server.ts':
    "The report target, the reporter's own list and the report author all read reportableEventWhere (eventVisibleWhere) and canViewEvent; only the moderator previews show a removed row, in the admin reports queue.",
  'lib/communities/modlog.server.ts': 'The public mod log keeps an event row only while the event is not taken down.',
  'lib/events/invites.server.ts':
    'invitableEvent carries eventVisibleWhere: no new invite to a removed event, and no pending invite to one in a list.',
  'lib/events/cohosts.server.ts':
    'memberEvent carries eventVisibleWhere: no co-host invite, answer or roster on a removed event (canManageEvent reads only the row it is given).',
  'lib/events/occurrences.server.ts':
    "loadSeries refuses a stamped event (moderatedAt): a removed series' dates are frozen and its guests are not told.",
  'lib/events/waitlist.server.ts':
    'promoteFromWaitlist promotes nobody on a stamped event (moderatedAt), so no promotion notice carries its title.',
};

/** Path -> why it may skip the rule. Only paths a non-admin cannot reach, or that show nothing of the event. */
export const EVENT_TAKEDOWN_EXEMPT: Readonly<Record<string, string>> = {
  ...PRIVATE_EVENT_EXEMPT,
  'lib/events/game-night-lobby.server.ts': 'Host and accepted co-host only on a member game night.',
  'lib/calendar/polls.server.ts':
    'Reads only the id of the event a locked-in poll made, for the poll organiser, invitee or respondent; no event content leaves.',
  'lib/calendar/office-hours.server.ts':
    'Office-hours bookings are never a member event, so no report type reaches them and nothing is stamped.',
  'lib/competitive/api/game-night.server.ts':
    'Admin-only writes on owner PLATFORM game nights, which cannot be reported.',
};

/** Every path classified for the event table (the registry the scan holds). */
export function classifiedEventReaders(): string[] {
  return [...new Set([...Object.keys(EVENT_TAKEDOWN_READ_PATHS), ...Object.keys(EVENT_TAKEDOWN_EXEMPT)])].sort();
}

// A read of the update table under any client name; and a read of an update through a relation of an event.
const UPDATE_TABLE_READ = /\b\w+\.eventUpdate\.(?:find\w*|count|groupBy|aggregate)\b/;
const RAW_UPDATE_TABLE = /\b(?:FROM|JOIN)\s+(?:"event_update"|event_update\b)/i;

/** Whether a source file reads the event-update table (`<client>.eventUpdate.find…`, or raw SQL on `event_update`). */
export function readsEventUpdateTable(source: string): boolean {
  const src = withoutComments(source);
  return UPDATE_TABLE_READ.test(src) || RAW_UPDATE_TABLE.test(src);
}

/** What a file must show to prove it applies the rule: one of these names, outside comments. */
export const TAKEDOWN_EVIDENCE = /\b(?:eventVisibleWhere|updateVisibleWhere|isTakenDown|canViewEvent|moderatedAt)\b/;

/** Whether `source` (comments stripped) carries evidence of the takedown rule. */
export function appliesTakedown(source: string): boolean {
  return TAKEDOWN_EVIDENCE.test(withoutComments(source));
}

/** The files among `sources` (path -> text) that read the event or the update table and are in neither list. */
export function unclassifiedTakedownReaders(
  sources: Readonly<Record<string, string>>,
  readsEvent: (source: string) => boolean,
): string[] {
  const listed = new Set(classifiedEventReaders());
  return Object.keys(sources)
    .filter((path) => !listed.has(path))
    .filter((path) => readsEvent(sources[path] ?? '') || readsEventUpdateTable(sources[path] ?? ''))
    .sort();
}
