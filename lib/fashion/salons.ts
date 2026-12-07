/**
 * RMH Fashion's three (fictional) salons: the allow-list for `?salon=` on `/rmh-fashion/appointments`, and the
 * hours the page's clocks and slots table are drawn from. Their words live with the page in
 * `components/rmhfashion/site/AppointmentsPage.tsx`; the numbers live here so they can be tested.
 */
export const SALON_IDS = ['galerie', 'trianon', 'orangerie'] as const;
export type SalonId = (typeof SALON_IDS)[number];

export function isSalonId(v: unknown): v is SalonId {
  return typeof v === 'string' && (SALON_IDS as readonly string[]).includes(v);
}

export interface SalonHours {
  /** IANA zone the salon keeps. */
  zone: string;
  /** Days it opens, 0 = Sunday to 6 = Saturday. */
  days: readonly number[];
  /** Opening and closing time in whole hours, 24-hour clock. */
  open: number;
  close: number;
}

export const SALON_HOURS: Record<SalonId, SalonHours> = {
  galerie: { zone: 'Europe/Paris', days: [2, 3, 4, 5, 6], open: 10, close: 19 },
  trianon: { zone: 'Europe/Stockholm', days: [3, 4, 5, 6, 0], open: 11, close: 18 },
  orangerie: { zone: 'Europe/London', days: [1, 2, 3, 4, 5, 6], open: 9, close: 20 },
};

/** The weekday (0 = Sunday) and minutes since midnight on a salon's wall clock at an instant. */
export function salonClock(id: SalonId, at: Date): { day: number; minutes: number } {
  const parts = new Intl.DateTimeFormat('en-US', {
    timeZone: SALON_HOURS[id].zone,
    weekday: 'short',
    hour: 'numeric',
    minute: 'numeric',
    hourCycle: 'h23',
  }).formatToParts(at);
  const get = (type: string) => parts.find((p) => p.type === type)?.value ?? '';
  const day = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'].indexOf(get('weekday'));
  return { day: Math.max(day, 0), minutes: (Number(get('hour')) % 24) * 60 + Number(get('minute')) };
}

export type SalonStatus =
  | { open: true; day: number; minutes: number; closesAt: number }
  | { open: false; day: number; minutes: number; opensDay: number; opensAt: number; daysAhead: number };

/** Whether a salon is open at an instant, and if not, when it next opens (always within a week). */
export function salonStatus(id: SalonId, at: Date): SalonStatus {
  const h = SALON_HOURS[id];
  const { day, minutes } = salonClock(id, at);
  if (h.days.includes(day) && minutes >= h.open * 60 && minutes < h.close * 60) {
    return { open: true, day, minutes, closesAt: h.close };
  }
  for (let ahead = 0; ahead <= 7; ahead++) {
    const d = (day + ahead) % 7;
    if (!h.days.includes(d)) continue;
    if (ahead === 0 && minutes >= h.open * 60) continue; // today's opening has gone
    return { open: false, day, minutes, opensDay: d, opensAt: h.open, daysAhead: ahead };
  }
  return { open: false, day, minutes, opensDay: h.days[0]!, opensAt: h.open, daysAhead: 7 };
}

/** Whether a salon opens on a calendar date given as `YYYY-MM-DD` (the value of a date input). */
export function opensOnDate(id: SalonId, ymd: string): boolean {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(ymd);
  if (!m) return false;
  const d = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])));
  if (Number.isNaN(d.getTime())) return false;
  return SALON_HOURS[id].days.includes(d.getUTCDay());
}
