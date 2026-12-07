/**
 * The ids of RMH Fashion's three (fictional) salons: the allow-list for `?salon=` on
 * `/rmh-fashion/appointments`. Their words live with the page in
 * `components/rmhfashion/site/AppointmentsPage.tsx`.
 */
export const SALON_IDS = ['galerie', 'trianon', 'orangerie'] as const;
export type SalonId = (typeof SALON_IDS)[number];

export function isSalonId(v: unknown): v is SalonId {
  return typeof v === 'string' && (SALON_IDS as readonly string[]).includes(v);
}
