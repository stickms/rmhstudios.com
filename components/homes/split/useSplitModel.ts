/**
 * RMHHomes, rent split: the state and arithmetic shared by the full page (the plan sheet) and the collapsed panel on a
 * listing. The rent, the shared share and the rooms live here; the URL mirror goes out through `onChange`.
 */
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { explainSplit, FEATURE_WEIGHTS, type RoomFeature } from '@/lib/homes/rent-split';
import { serializeRentSplit, type RentSplitState, type RoomInput } from '@/lib/homes/rent-split-url';
import { currentDocumentLocale, formatNumber } from '@/lib/core/format';

export const FEATURES = Object.keys(FEATURE_WEIGHTS) as RoomFeature[];

/** An amount in a language, isolated (FSI...PDI) so a right-to-left sentence keeps its currency and figure together.
 *  Pass the active i18n language: the document's lang is not set on the server, so it would not hydrate. */
export const moneyIn = (locale: string) => (cents: number) =>
  `\u2068${formatNumber(cents / 100, locale, { style: 'currency', currency: 'USD' })}\u2069`;

export const money = (cents: number) => moneyIn(currentDocumentLocale())(cents);

export function useSplitModel(initial: RentSplitState, onChange?: (state: RentSplitState) => void) {
  const { t } = useTranslation('f-ladder-homes');
  const [rent, setRent] = useState(String(initial.rent));
  const [shared, setShared] = useState(initial.shared);
  const [rooms, setRooms] = useState<RoomInput[]>(initial.rooms);

  const rentNum = Number(rent);
  const valid = Number.isFinite(rentNum) && rentNum > 0 && rentNum <= 100_000;
  const state: RentSplitState = { rent: valid ? rentNum : initial.rent, shared, rooms };

  useEffect(() => {
    if (valid) onChange?.(state);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [rent, shared, rooms]);

  const totalCents = valid ? Math.round(rentNum * 100) : 0;
  const details = useMemo(
    () => explainSplit(totalCents, rooms.map((r, i) => ({ id: String(i), area: r.area, features: r.features })), shared / 100),
    [totalCents, rooms, shared],
  );
  const sharedTotal = details.reduce((a, d) => a + d.sharedCents, 0);
  const privateTotal = totalCents - sharedTotal;
  const totalPoints = details.reduce((a, d) => a + d.points, 0);
  const sum = details.reduce((a, d) => a + d.cents, 0);

  const featureLabel: Record<RoomFeature, string> = {
    'private-bath': t('rs-f-bath', { defaultValue: 'Private bath' }),
    balcony: t('rs-f-balcony', { defaultValue: 'Balcony' }),
    'walk-in-closet': t('rs-f-closet', { defaultValue: 'Walk-in closet' }),
    'no-window': t('rs-f-nowindow', { defaultValue: 'No window' }),
    'shared-wall-noise': t('rs-f-noise', { defaultValue: 'Noisy wall' }),
  };
  const patch = (i: number, p: Partial<RoomInput>) =>
    setRooms((cur) => cur.map((r, j) => (j === i ? { ...r, ...p } : r)));
  const params = new URLSearchParams(serializeRentSplit(state)).toString();
  const shareUrl = typeof window === 'undefined' ? '' : `${window.location.origin}/homes/rent-split?${params}`;

  return {
    t,
    rent,
    setRent,
    shared,
    setShared,
    rooms,
    setRooms,
    patch,
    valid,
    totalCents,
    details,
    sharedTotal,
    privateTotal,
    totalPoints,
    sum,
    featureLabel,
    shareUrl,
  };
}
