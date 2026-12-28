/**
 * Pure iCalendar (RFC 5545) builders for RMHEvents — client-safe (no database,
 * no node:* deps), so the API route and any future client-side "download .ics"
 * affordance can share them.
 *
 * `eventToICS` wraps a single event; `calendarFeedICS` wraps many (a per-user
 * calendar feed). Both emit a full VCALENDAR so the output is importable as-is.
 *
 * Correctness notes:
 * - CRLF line endings throughout (RFC 5545 §3.1).
 * - Content lines are folded at 75 octets with a CRLF + single-space
 *   continuation; folding is byte-aware and never splits a UTF-8 codepoint
 *   (titles/descriptions can contain emoji).
 * - TEXT values (SUMMARY/DESCRIPTION/LOCATION) escape `\ ; ,` and newlines.
 * - Timestamps are emitted in UTC as `YYYYMMDDTHHMMSSZ`.
 */

export interface ICSEvent {
  /** Stable id — used to build the UID. */
  id: string;
  title: string;
  description?: string | null;
  /** Start instant (Date or ISO string). */
  startsAt: Date | string;
  /** End instant (Date or ISO string), if any. */
  endsAt?: Date | string | null;
  /** Human-readable venue/location line (venueRef, URL, community name…). */
  location?: string | null;
  /** Link back to the event / venue. */
  url?: string | null;
  /** When set, the event is exported with STATUS:CANCELLED. */
  canceledAt?: Date | string | null;
  /**
   * Revision counter (RFC 5545 §3.8.7.4). A subscribing calendar only replaces
   * an event it already holds when the incoming copy has a HIGHER `SEQUENCE`;
   * without one, a `PUBLISH` feed that moves an event can leave the old time
   * sitting on a phone indefinitely. Must be a non-negative integer that only
   * ever increases for a given UID — deriving it from the row's `updatedAt` is
   * the usual way. Omitted means 0, which is right for an event that is
   * exported once and never revised.
   */
  sequence?: number;
  /**
   * `CATEGORIES` — lets a subscribing calendar group or colour entries by source
   * (the personal feed tags each entry: "Event", "Tournament", "Office hours"…).
   */
  categories?: string[];
  /**
   * Minutes before the start at which the calendar app should alert (one
   * `VALARM`). Omitted means no alarm, which is right for a bulk feed.
   */
  alarmMinutes?: number;
  /**
   * `RECURRENCE-ID` (RFC 5545 §3.8.4.4) — this entry stands in for the occurrence of a repeating event
   * that started at this instant: a date the host moved (s06-10), published under the UID it always had.
   */
  recurrenceId?: Date | string;
  /**
   * An all-day entry on this calendar day (`YYYY-MM-DD`, the day the member sees): emitted as `DTSTART;VALUE=DATE`
   * with the next day as `DTEND`, so it lands on the same day in every viewer's zone. `startsAt` is still required
   * (the feed sorts and windows on it) but is not written.
   */
  allDay?: string;
  /** `EXDATE` (§3.8.5.1) — occurrence starts that do not happen: a date the host skipped (s06-10). */
  exdates?: (Date | string)[];
}

/** Calendar-level properties, for a feed clients subscribe to rather than import once. */
export interface ICSCalendarOptions {
  /**
   * `X-WR-CALNAME` — the name Apple Calendar, Google Calendar and Outlook show
   * in the sidebar. Non-standard, and universally implemented; without it a
   * subscription is listed under its URL.
   */
  name?: string;
  /** `X-WR-CALDESC` — the subtitle shown beside the name. */
  description?: string;
  /**
   * How often a subscriber should re-poll, in minutes. Emitted as both
   * `REFRESH-INTERVAL` (RFC 7986) and `X-PUBLISHED-TTL` (what Outlook reads),
   * because no single property is honoured everywhere. Clients treat it as a
   * hint and generally poll no faster than their own floor.
   */
  refreshMinutes?: number;
}

const PRODID = '-//RMH Studios//RMHEvents//EN';
const UID_DOMAIN = 'rmhstudios.com';

const encoder = new TextEncoder();

/** Escape a TEXT value per RFC 5545 §3.3.11. */
function escapeText(value: string): string {
  return value.replace(/\\/g, '\\\\').replace(/;/g, '\\;').replace(/,/g, '\\,').replace(/\r?\n/g, '\\n');
}

/** Format a Date/ISO string as a UTC `YYYYMMDDTHHMMSSZ` stamp. */
function toUtcStamp(value: Date | string): string {
  const date = value instanceof Date ? value : new Date(value);
  return date
    .toISOString()
    .replace(/[-:]/g, '')
    .replace(/\.\d{3}Z$/, 'Z');
}

/** `YYYY-MM-DD` as the `YYYYMMDD` of an iCalendar DATE value. */
function dateStamp(day: string): string {
  return day.replace(/-/g, '');
}

/** The calendar day after `YYYY-MM-DD` (an all-day entry's exclusive end). */
function nextDay(day: string): string {
  const [y, m, d] = day.split('-').map(Number);
  return new Date(Date.UTC(y!, m! - 1, d! + 1)).toISOString().slice(0, 10);
}

/**
 * Fold one logical content line into physical lines of at most 75 octets,
 * continuation lines prefixed with a single space. Iterates by codepoint so a
 * multibyte character is never split across the fold boundary.
 */
function foldLine(line: string): string {
  const physical: string[] = [];
  let current = '';
  let currentBytes = 0;
  for (const ch of line) {
    const chBytes = encoder.encode(ch).length;
    // The first physical line may hold 75 octets; continuation lines reserve one
    // octet for the leading space that is prepended when they are joined.
    const max = physical.length === 0 ? 75 : 74;
    if (currentBytes + chBytes > max) {
      physical.push(current);
      current = ch;
      currentBytes = chBytes;
    } else {
      current += ch;
      currentBytes += chBytes;
    }
  }
  physical.push(current);
  return physical.map((l, i) => (i === 0 ? l : ` ${l}`)).join('\r\n');
}

/** An http(s) URL as its normalised serialisation, or null. */
function safeIcsUrl(raw: string | null | undefined): string | null {
  if (!raw) return null;
  try {
    const url = new URL(raw);
    return url.protocol === 'https:' || url.protocol === 'http:' ? url.href : null;
  } catch {
    return null;
  }
}

/**
 * Control characters (all but tab) dropped from every logical line before folding. TEXT values are already escaped,
 * so nothing legitimate is lost; this is what keeps a raw CR/LF in any value from injecting its own properties.
 */
// eslint-disable-next-line no-control-regex -- stripping control characters is the point
const LINE_CONTROL_CHARS = /[\u0000-\u0008\u000a-\u001f\u007f]/g;

/** Build the unfolded property lines for one VEVENT. */
function veventLines(event: ICSEvent, dtstamp: string): string[] {
  const lines: string[] = [
    'BEGIN:VEVENT',
    `UID:${event.id}@${UID_DOMAIN}`,
    `DTSTAMP:${dtstamp}`,
    event.allDay ? `DTSTART;VALUE=DATE:${dateStamp(event.allDay)}` : `DTSTART:${toUtcStamp(event.startsAt)}`,
  ];
  if (event.recurrenceId) lines.push(`RECURRENCE-ID:${toUtcStamp(event.recurrenceId)}`);
  if (event.exdates?.length) lines.push(`EXDATE:${event.exdates.map(toUtcStamp).join(',')}`);
  if (event.allDay) lines.push(`DTEND;VALUE=DATE:${dateStamp(nextDay(event.allDay))}`);
  else if (event.endsAt) lines.push(`DTEND:${toUtcStamp(event.endsAt)}`);
  lines.push(`SUMMARY:${escapeText(event.title)}`);
  if (event.description) lines.push(`DESCRIPTION:${escapeText(event.description)}`);
  if (event.location) lines.push(`LOCATION:${escapeText(event.location)}`);
  // URL is a URI value type (not TEXT), so it is not TEXT-escaped. It is re-parsed instead: only http(s), written
  // as the WHATWG serialisation, which cannot carry CR/LF, so a stored value can never start a new property line.
  const url = safeIcsUrl(event.url);
  if (url) lines.push(`URL:${url}`);
  lines.push(`STATUS:${event.canceledAt ? 'CANCELLED' : 'CONFIRMED'}`);
  if (event.sequence) lines.push(`SEQUENCE:${Math.max(0, Math.floor(event.sequence))}`);
  if (event.categories?.length) {
    lines.push(`CATEGORIES:${event.categories.map(escapeText).join(',')}`);
  }
  if (event.alarmMinutes && event.alarmMinutes > 0) {
    lines.push(
      'BEGIN:VALARM',
      'ACTION:DISPLAY',
      `DESCRIPTION:${escapeText(event.title)}`,
      `TRIGGER:-PT${Math.floor(event.alarmMinutes)}M`,
      'END:VALARM',
    );
  }
  lines.push('END:VEVENT');
  return lines;
}

/** Wrap one or more events in a VCALENDAR envelope, folded, CRLF-terminated. */
function buildCalendar(events: ICSEvent[], options: ICSCalendarOptions = {}): string {
  const dtstamp = toUtcStamp(new Date());
  const lines: string[] = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    `PRODID:${PRODID}`,
    'CALSCALE:GREGORIAN',
    'METHOD:PUBLISH',
  ];
  if (options.name) {
    lines.push(`X-WR-CALNAME:${escapeText(options.name)}`);
    // RFC 7986 NAME, for the clients that read the standard property rather
    // than the Apple-era X- one. Emitting both is what makes the feed name
    // itself correctly everywhere.
    lines.push(`NAME:${escapeText(options.name)}`);
  }
  if (options.description) {
    lines.push(`X-WR-CALDESC:${escapeText(options.description)}`);
    lines.push(`DESCRIPTION:${escapeText(options.description)}`);
  }
  if (options.refreshMinutes && options.refreshMinutes > 0) {
    const minutes = Math.floor(options.refreshMinutes);
    lines.push(`REFRESH-INTERVAL;VALUE=DURATION:PT${minutes}M`);
    lines.push(`X-PUBLISHED-TTL:PT${minutes}M`);
  }
  for (const event of events) lines.push(...veventLines(event, dtstamp));
  lines.push('END:VCALENDAR');
  return lines.map((line) => foldLine(line.replace(LINE_CONTROL_CHARS, ''))).join('\r\n') + '\r\n';
}

/** A single-event calendar (one VEVENT) — for `GET /api/events/:id/ics`. */
export function eventToICS(event: ICSEvent): string {
  return buildCalendar([event]);
}

/** A multi-event calendar (many VEVENTs) — for a per-user or per-table feed. */
export function calendarFeedICS(events: ICSEvent[], options?: ICSCalendarOptions): string {
  return buildCalendar(events, options);
}
