import { useTranslation } from 'react-i18next';
import { Box } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { requestWorld } from '@/lib/world/open';
import { clearFlat } from '@/lib/world/where';

/**
 * The way back into the world on a feed page the reader has read flat (docs/world.md): it opens on the clock and
 * re-arms the page, so scrolling bends it again. Hidden under 1024px (`max-lg:hidden`, Tailwind's `lg` is 64rem), where
 * the world does not open (`worldAvailable`, lib/world/open.ts). No key does this (owner, 2026-12-06).
 */
export function WorldButton() {
  const { t } = useTranslation('feed');
  return (
    <Button
      variant="ghost"
      size="sm"
      className="world-button max-lg:hidden"
      title={t('world-shortcut', { defaultValue: 'Open this page in 3D' })}
      onClick={() => {
        clearFlat(window.location.pathname);
        requestWorld('open');
      }}
    >
      <Box aria-hidden />
      {t('world-open', { defaultValue: 'Open in 3D' })}
    </Button>
  );
}
