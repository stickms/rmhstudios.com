import { useTranslation } from 'react-i18next';

/**
 * X12 — the `ALT` chip on a feed image whose author described it. Purely
 * visual: the description is already the image's `alt` (and the grid button's
 * accessible name), so the chip is hidden from assistive tech and the hover
 * title carries the text for sighted readers. No payload change — alt text
 * already travels with every feed item.
 */
export function AltChip({ alt }: { alt: string | undefined }) {
  const { t } = useTranslation('f-feed-plus');
  if (!alt?.trim()) return null;
  return (
    <span
      aria-hidden
      title={alt}
      className="pointer-events-auto absolute bottom-2 start-2 z-10 inline-flex h-6 items-center rounded-full bg-site-media-scrim-strong px-2 text-xs font-semibold leading-none text-site-media-ink"
    >
      {t('alt-chip', { defaultValue: 'ALT' })}
    </span>
  );
}
