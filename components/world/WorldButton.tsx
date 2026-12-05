import { useTranslation } from 'react-i18next';
import { Box } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { requestWorld } from '@/lib/world/open';

/** Explore's way back into the world once the reader has chosen the search view (docs/world.md). */
export function WorldButton() {
  const { t } = useTranslation('feed');
  return (
    <Button
      variant="ghost"
      size="sm"
      className="world-button"
      // The `~` shortcut's label (lib/shortcuts/registry.ts) is declared here, where the extractor can see it.
      title={t('world-shortcut', { defaultValue: 'Open this page in 3D' })}
      onClick={() => requestWorld('open')}
    >
      <Box aria-hidden />
      {t('world-open', { defaultValue: 'Open in 3D' })}
      <kbd className="t-meta">~</kbd>
    </Button>
  );
}
