import { useTranslation } from 'react-i18next';
import { Box } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { requestWorld } from '@/lib/world/open';
import { clearFlat } from '@/lib/world/where';

/**
 * "Open in 3D" (docs/world.md), on Explore and at the top of every feed page's column (`HomeFeed`, `PageLayout`): it
 * opens the world on the clock. Explore reads flat and is never armed, so this is how it opens there; on a feed page it
 * clears the page's flat mark first, so a page read flat is armed again and scrolling bends it. Shown at every width
 * (owner, 2026-12-06: "ensure the 3d works fully on mobile"); 44px tall on a touch screen (the small Button's own
 * `pointer-coarse:h-11`). No key does this (owner, 2026-12-06).
 */
export function WorldButton() {
  const { t } = useTranslation('feed');
  return (
    <Button
      variant="ghost"
      size="sm"
      className="world-button"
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
