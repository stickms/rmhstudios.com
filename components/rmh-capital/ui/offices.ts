/**
 * The firm's offices, west to east, for the two places that show them: Contact's "Our offices" (ContactPage.tsx) and
 * the journey's "Who we are" (journey/FirmOffices.tsx). The globe's own geometry for them is in
 * scene/globe/globe-math.ts (`GLOBE_OFFICES`), in the same order.
 */
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { OfficeId } from '../scene/globe/globe-math';
import type { PlateName } from './plates';

/** Each office's longitude in whole degrees (west is negative), its time zone and its picture. */
export const OFFICE_AXIS = [
  { id: 'la', lon: -118, zone: 'America/Los_Angeles', plate: 'office-los-angeles' },
  { id: 'chicago', lon: -88, zone: 'America/Chicago', plate: 'office-chicago' },
  { id: 'ny', lon: -74, zone: 'America/New_York', plate: 'office-new-york' },
  { id: 'london', lon: 0, zone: 'Europe/London', plate: 'office-london' },
  { id: 'zurich', lon: 9, zone: 'Europe/Zurich', plate: 'office-zurich' },
  { id: 'telaviv', lon: 35, zone: 'Asia/Jerusalem', plate: 'office-tel-aviv' },
  { id: 'riyadh', lon: 47, zone: 'Asia/Riyadh', plate: 'office-riyadh' },
  { id: 'dubai', lon: 55, zone: 'Asia/Dubai', plate: 'office-dubai' },
  { id: 'sg', lon: 104, zone: 'Asia/Singapore', plate: 'office-singapore' },
  { id: 'hk', lon: 114, zone: 'Asia/Hong_Kong', plate: 'office-hong-kong' },
  { id: 'shanghai', lon: 121, zone: 'Asia/Shanghai', plate: 'office-shanghai' },
  { id: 'tokyo', lon: 140, zone: 'Asia/Tokyo', plate: 'office-tokyo' },
] as const satisfies readonly { id: OfficeId; lon: number; zone: string; plate: PlateName }[];

export const OFFICE_IDS: readonly OfficeId[] = OFFICE_AXIS.map((o) => o.id);

/** The index of the office whose meridian is nearest `lon`. */
export function nearestOfficeIndex(lon: number): number {
  let best = 0;
  OFFICE_AXIS.forEach((o, i) => {
    if (Math.abs(o.lon - lon) < Math.abs(OFFICE_AXIS[best]!.lon - lon)) best = i;
  });
  return best;
}

/** The offices with their city names, their roles and what their pictures show, in the reader's language. */
export function useOffices() {
  const { t } = useTranslation('c-rmh-capital');
  const city: Record<OfficeId, string> = {
    la: t('ax-office-la', { defaultValue: 'Los Angeles' }),
    chicago: t('ax-office-chicago', { defaultValue: 'Chicago' }),
    ny: t('hb-office-ny', { defaultValue: 'New York' }),
    london: t('hb-office-london', { defaultValue: 'London' }),
    zurich: t('ax-office-zurich', { defaultValue: 'Zurich' }),
    telaviv: t('ax-office-telaviv', { defaultValue: 'Tel Aviv' }),
    riyadh: t('ax-office-riyadh', { defaultValue: 'Riyadh' }),
    dubai: t('ax-office-dubai', { defaultValue: 'Dubai' }),
    sg: t('hb-office-sg', { defaultValue: 'Singapore' }),
    hk: t('ax-office-hk', { defaultValue: 'Hong Kong' }),
    shanghai: t('ax-office-shanghai', { defaultValue: 'Shanghai' }),
    tokyo: t('ax-office-tokyo', { defaultValue: 'Tokyo' }),
  };
  const role: Record<OfficeId, string> = {
    la: t('ax-office-la-role', { defaultValue: 'West Coast' }),
    chicago: t('ax-office-chicago-role', { defaultValue: 'Midwest' }),
    ny: t('ny-desc', { defaultValue: 'Global headquarters' }),
    london: t('ax-office-london-role-r2', { defaultValue: 'United Kingdom' }),
    zurich: t('ax-office-zurich-role', { defaultValue: 'Switzerland' }),
    telaviv: t('ax-office-telaviv-role', { defaultValue: 'Israel' }),
    riyadh: t('ax-office-riyadh-role', { defaultValue: 'Saudi Arabia' }),
    dubai: t('ax-office-dubai-role', { defaultValue: 'Gulf' }),
    sg: t('ax-office-sg-role-r2', { defaultValue: 'Southeast Asia' }),
    hk: t('ax-office-hk-role', { defaultValue: 'Greater China' }),
    shanghai: t('ax-office-shanghai-role', { defaultValue: 'Mainland China' }),
    tokyo: t('ax-office-tokyo-role', { defaultValue: 'Japan' }),
  };
  const alt: Record<OfficeId, string> = {
    la: t('ax-contact-plate-la', { defaultValue: 'Downtown Los Angeles at dusk, seen across the city' }),
    chicago: t('ax-contact-plate-chicago', { defaultValue: 'The Chicago skyline at sunset above the rooftops' }),
    ny: t('ax-contact-plate-ny-v2', { defaultValue: 'The Manhattan skyline at dusk' }),
    london: t('ax-contact-plate-london-v2', { defaultValue: 'Office towers in the City of London' }),
    zurich: t('ax-contact-plate-zurich', { defaultValue: 'The old town of Zurich along the Limmat river' }),
    telaviv: t('ax-contact-plate-telaviv', { defaultValue: 'Towers on the Tel Aviv waterfront, seen from the sea' }),
    riyadh: t('ax-contact-plate-riyadh', { defaultValue: 'The Kingdom Centre tower in Riyadh at dusk' }),
    dubai: t('ax-contact-plate-dubai', { defaultValue: 'The Dubai skyline across the water at night' }),
    sg: t('ax-contact-plate-sg-v2', { defaultValue: "Singapore's business district across Marina Bay at night" }),
    hk: t('ax-contact-plate-hk', { defaultValue: 'The towers of Central, Hong Kong, across Victoria Harbour at night' }),
    shanghai: t('ax-contact-plate-shanghai', { defaultValue: 'The Lujiazui skyline in Shanghai across the Huangpu River' }),
    tokyo: t('ax-contact-plate-tokyo', { defaultValue: 'Office towers in Marunouchi, Tokyo, over a line of pines' }),
  };
  return OFFICE_AXIS.map((o) => ({ ...o, city: city[o.id], role: role[o.id], alt: alt[o.id] }));
}

/** The time in a zone, formatted for the reader's language; empty until the page has mounted. */
export function useClocks() {
  const [now, setNow] = useState<number | null>(null);
  useEffect(() => {
    setNow(Date.now());
    const id = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(id);
  }, []);
  return (zone: string): string => {
    if (now === null) return '';
    try {
      return new Intl.DateTimeFormat(document.documentElement.lang || undefined, { hour: 'numeric', minute: '2-digit', timeZone: zone }).format(
        now,
      );
    } catch {
      return '';
    }
  };
}
