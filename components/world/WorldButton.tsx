import { useTranslation } from 'react-i18next';
import { Box } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { requestWorld } from '@/lib/world/open';
import { clearFlat } from '@/lib/world/where';

/**
 * The way back into the world on a feed page the reader has read flat (docs/world.md): it opens on the clock and
 * re-arms the page, so scrolling bends it again. Shown at every width (owner, 2026-12-06: "ensure the 3d works fully on
 * mobile"), in the column's flow at its top, so on a phone it crowds neither the editions bar nor the docked globe. At
 * least 44px tall on a touch screen. No key does this (owner, 2026-12-06).
 */
export function WorldButton() {
  const { t } = useTranslation('feed');
  return (
    <Button
      variant="ghost"
      size="sm"
      className="world-button pointer-coarse:min-h-11"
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
