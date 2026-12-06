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
  'lib/digest/assemble.server.ts':
    'Reads only events the member has an Rsvp for, and an Rsvp is one of the ways in the private rule admits.',
};

/** Path -> why it may skip the rule. Only paths a non-admin cannot reach. */
export const PRIVATE_EVENT_EXEMPT: Readonly<Record<string, string>> = {
  'lib/admin/lookup.server.ts': 'Admin-only lookup (the admin console).',
  'lib/schedule/api/schedule.admin.server.ts': 'Admin-only grid editor (auth: admin).',
};

const EVENT_TABLE_READ = /\b(?:prisma|tx|db)\.event\.(?:find\w*|count|groupBy|aggregate)\b/;
const RAW_EVENT_TABLE = /\b(?:FROM|JOIN)\s+(?:"event"|event\s+\w)/;
const NESTED_EVENT_READ = /\b(?:prisma|tx|db)\.(?:rsvp|eventInvite|eventUpdate)\.find\w*\(/;
const NESTED_EVENT_SELECT = /\bevent\s*:\s*(?:true\b|\{\s*(?:select|include)\s*:)/;

/** Source with its comments removed, so a sentence about `prisma.event.findMany` is not a read of it. */
export function withoutComments(src: string): string {
  return src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`\\])\/\/.*$/gm, '$1');
}

/**
 * Whether a source file reads the event table: `prisma.event.find…` / `count` / `groupBy` / `aggregate` (also `tx.` and
 * `db.`), a raw SQL `FROM event e` / `JOIN "event"`, or an `include`/`select` of `event:` from `rsvp`, `eventInvite` or
 * `eventUpdate`.
 */
export function readsEventTable(source: string): boolean {
  const src = withoutComments(source);
  return (
    EVENT_TABLE_READ.test(src) ||
    RAW_EVENT_TABLE.test(src) ||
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
