/**
 * The three date shapes the rideshare and community screens print, from `Intl` in the viewer's time zone.
 * English month and weekday names, matching what `date-fns` `format()` gave these screens.
 */

const medium = new Intl.DateTimeFormat('en-US', { dateStyle: 'medium' });
const time = new Intl.DateTimeFormat('en-US', { hour: 'numeric', minute: '2-digit', hour12: true });
const parts = new Intl.DateTimeFormat('en-US', { weekday: 'short', day: 'numeric', month: 'short' });

/** "Dec 3, 2026" */
export function formatMediumDate(date: Date): string {
  return medium.format(date);
}

/** "3:05 PM" */
function clock(date: Date): string {
  return time.format(date).replace(/[  ]/g, ' ');
}

/** "Thu 3:05 PM" */
export function formatWeekdayTime(date: Date): string {
  const weekday = parts.formatToParts(date).find((p) => p.type === 'weekday')?.value ?? '';
  return `${weekday} ${clock(date)}`;
}

/** "Thu 3 Dec, 3:05 PM" */
export function formatWeekdayDateTime(date: Date): string {
  const p = parts.formatToParts(date);
  const get = (type: string) => p.find((x) => x.type === type)?.value ?? '';
  return `${get('weekday')} ${get('day')} ${get('month')}, ${clock(date)}`;
}
