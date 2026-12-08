/**
 * The sheet reference at the top of every page's head: DM Mono capitals, "SHEET 3 OF 6 / COMPARE", with an optional
 * trailing note. One head for every page: this line over a Familjen h1 (scheme 2.6).
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { SHEET, type HomesPageKey } from '@/lib/homes/pages';

export function SheetRef({ page, note, className }: { page: Exclude<HomesPageKey, 'status'>; note?: ReactNode; className?: string }) {
  const { t } = useTranslation('c-homes');
  const names: Record<Exclude<HomesPageKey, 'status'>, string> = {
    index: t('menu-index', { defaultValue: 'Browse' }),
    listing: t('sheet-name-listing', { defaultValue: 'Listing' }),
    compare: t('menu-compare', { defaultValue: 'Compare' }),
    submit: t('menu-submit', { defaultValue: 'Post a listing' }),
    manage: t('menu-manage', { defaultValue: 'Your homes' }),
    split: t('menu-split', { defaultValue: 'Rent split' }),
  };
  return (
    <p className={`hm-ref hm-sheetref${className ? ` ${className}` : ''}`} suppressHydrationWarning>
      {t('sheet-ref', { defaultValue: 'Sheet {{n}} of 6 / {{name}}', n: SHEET[page], name: names[page] })}
      {note ? <span> · {note}</span> : null}
    </p>
  );
}
