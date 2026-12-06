/**
 * Every server path that reads events, and how it keeps a PRIVATE one from someone who may not see it (s17-10).
 *
 * A PRIVATE member event is the host's, its co-hosts', its invitees' and the people's with an RSVP (and, for a poll's
 * event, the poll's invitees: `canViewPrivateEvent` in `lib/events.server.ts`). An invite makes the event reachable
 * from more places, so each reader is named here with the one line of evidence that it applies the rule, and
 * `lib/events/__tests__/private-readers.test.ts` DERIVES the readers from the source (a read of the event table, in
 * any form) and fails on any file that is in neither list. Add a reader and this list in the same change; sprint 17
 * feature 16 builds its takedown registry from `PRIVATE_EVENT_READ_PATHS`.
 *
 * The scan, not this list, is the authority: a list nobody checks is how sprint 03 leaked drafts.
 */

/** Path -> the evidence that it applies the private rule: it calls `canViewEvent`, or reads only rows the rule already admits. */
export const PRIVATE_EVENT_READ_PATHS: Readonly<Record<string, string>> = {
  'lib/events.server.ts':
    'Defines canViewEvent / canViewPrivateEvent (host, co-hosts, invitees, RSVPs, poll invitees); getEvent, rsvp and every list go through it, and the public lists read visibility PUBLIC only.',
  'lib/events/cohosts.server.ts':
    'Reads one event to decide who may manage it; answers "not found" to anyone who is not the host or a co-host.',
  'lib/events/occurrences.server.ts':
    'Host-or-co-host (or admin) writes: setOverride and restoreOccurrence call assertHostOrAdmin, which uses canManageEvent, before loadSeries reads the event.',
  'lib/events/updates.server.ts':
    'Reading an update goes through canViewEvent; the feed carries only updates of events its owner can view.',
  'lib/events/waitlist.server.ts':
    'Seat state is read inside the RSVP path, which starts at canViewEvent; the host views (assertHostOrAdmin) use canManageEvent.',
  'lib/events/invites.server.ts':
    'Host and accepted co-host only (canManageEvent); an invitee reads only their own invite rows, and only for events they can still see.',
  'lib/events/game-night-lobby.server.ts': 'Host and accepted co-host only (canManageEvent) on a member game night.',
  'lib/calendar/my-events.server.ts':
    'Reads events the member has an Rsvp for, hosts, or was invited to (canViewEvent on the invited ones).',
  'lib/calendar/feed.server.ts': 'Reads owner PLATFORM, visibility PUBLIC slots only.',
  'lib/calendar/polls.server.ts':
    'Reads only the id of the event a locked-in poll made, for a viewer who already holds that poll (organiser, invitee or respondent).',
  'lib/calendar/office-hours.server.ts':
    'Office-hours bookings (kind office-hours, not member events): the public sees only which times are taken, and a booking itself only its host and guest.',
  'lib/competitive/game-night.server.ts': 'Reads owner PLATFORM, visibility PUBLIC game nights only.',
  'lib/competitive/api/game-night.server.ts': 'Admin-only writes on owner PLATFORM game nights.',
  'lib/schedule/grid.server.ts': 'The public grid reads visibility PUBLIC only; "Yours" goes through myEventInputs.',
  'lib/api/v1/events.server.ts': 'Every row goes through canViewEvent (visible()) before it leaves.',
  'app/routes/api/events/$id/ics.ts':
    'Calls canViewEvent with the signed-in viewer; a private event answers 404 and is never shared-cached.',
  'lib/communities/modlog.server.ts': 'The public mod log keeps an event row only while the event is PUBLIC.',
  'lib/moderation/event-reports.server.ts':
    'A report of an event or update goes through canViewEvent with the reporter, so a private event is a 404 to a stranger; the moderator previews are admin-only (the reports queue).',
  'lib/digest/assemble.server.ts':
    'Reads only events the member has an Rsvp for, and an Rsvp is one of the ways in the private rule admits.',
};

/** Path -> why it may skip the rule. Only paths a non-admin cannot reach. */
export const PRIVATE_EVENT_EXEMPT: Readonly<Record<string, string>> = {
  'lib/admin/lookup.server.ts': 'Admin-only lookup (the admin console).',
  'lib/schedule/api/schedule.admin.server.ts': 'Admin-only grid editor (auth: admin).',
  'lib/moderation/removal-restore.server.ts':
    "Removal reviews (s17-16): the title of a removed event or update, read for its own host's or author's removals list or for an admin deciding a review.",
};

// Any client name (`prisma`, `tx`, `db`, `client`, ...), so a reader cannot slip past by naming its handle differently.
const EVENT_TABLE_READ = /\b\w+\.event\.(?:find\w*|count|groupBy|aggregate)\b/;
// Raw SQL in either case: `FROM event e`, `join "event"`.
const RAW_EVENT_TABLE = /\b(?:FROM|JOIN)\s+(?:"event"|event\s+\w)/i;
// A read of a row that hangs off an event, with the event included or selected.
const NESTED_EVENT_READ = /\b\w+\.(?:rsvp|eventInvite|eventUpdate|eventCohost|eventOccurrenceOverride)\.find\w*\(/;
const NESTED_EVENT_SELECT = /\bevent\s*:\s*(?:true\b|\{\s*(?:select|include)\s*:)/;
// The event relations on other models: a member's hosted events, a community's calendar.
const RELATION_EVENT_READ = /\b(?:eventsHostedV2|calendarEvents)\s*:/;

/** Source with its comments removed, so a sentence about `prisma.event.findMany` is not a read of it. */
export function withoutComments(src: string): string {
  return src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`\\])\/\/.*$/gm, '$1');
}

/**
 * Whether a source file reads the event table: `<client>.event.find…` / `count` / `groupBy` / `aggregate` under any
 * client name, raw SQL `FROM event e` / `join "event"` in either case, an `include`/`select` of `event:` from `rsvp`,
 * `eventInvite`, `eventUpdate`, `eventCohost` or `eventOccurrenceOverride`, or the `eventsHostedV2` / `calendarEvents`
 * relation of a user or community.
 */
export function readsEventTable(source: string): boolean {
  const src = withoutComments(source);
  return (
    EVENT_TABLE_READ.test(src) ||
    RAW_EVENT_TABLE.test(src) ||
    RELATION_EVENT_READ.test(src) ||
    (NESTED_EVENT_READ.test(src) && NESTED_EVENT_SELECT.test(src))
  );
}

/** The files among `sources` (path -> text) that read the event table and are in neither list. */
export function unclassifiedReaders(sources: Readonly<Record<string, string>>): string[] {
  return Object.keys(sources)
    .filter((path) => !(path in PRIVATE_EVENT_READ_PATHS) && !(path in PRIVATE_EVENT_EXEMPT))
    .filter((path) => readsEventTable(sources[path] ?? ''))
    .sort();
}
