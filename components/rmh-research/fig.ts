/**
 * Figure formatting hooks for the Concept-script pages: counts and dates in the reader's language with Western digits
 * on Arabic pages (the owner's decision, notation.tsx `figureLocale`). `shared.tsx` `useNumber` is the older, locale
 * digit version still read by the pages not yet rebuilt.
 */
import { useTranslation } from 'react-i18next';
import { figureLocale, formatFigure } from './notation';

export function useFig() {
  const { i18n } = useTranslation();
  return (n: number) => formatFigure(n, i18n.language);
}

export function useFigList() {
  const { i18n } = useTranslation();
  const fmt = new Intl.ListFormat(figureLocale(i18n.language), { style: 'long', type: 'conjunction' });
  return (items: readonly string[]) => fmt.format(items);
}
