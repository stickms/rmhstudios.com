/**
 * Figure formatting hooks: counts and dates in the reader's language with Western digits on Arabic pages (the owner's
 * decision; the formats live in paper/figures.ts).
 */
import { useTranslation } from 'react-i18next';
import { figureLocale, formatFigure } from './paper/figures';

export function useFig() {
  const { i18n } = useTranslation();
  return (n: number) => formatFigure(n, i18n.language);
}

export function useFigList() {
  const { i18n } = useTranslation();
  const fmt = new Intl.ListFormat(figureLocale(i18n.language), { style: 'long', type: 'conjunction' });
  return (items: readonly string[]) => fmt.format(items);
}
