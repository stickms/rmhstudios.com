import { useTranslation } from 'react-i18next';
import { Box } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { requestWorld } from '@/lib/world/open';
import { clearFlat } from '@/lib/world/where';

/**
 * "Open in 3D", on Explore (docs/world.md): Explore reads flat and is never armed, so this is how it opens in the world,
 * on the clock. It clears the page's flat mark first, which matters only on a feed page (none carries the button now):
 * there it would arm the page again, so scrolling bends it. Hidden under 1024px (`max-lg:hidden`, Tailwind's `lg` is 64rem), where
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
