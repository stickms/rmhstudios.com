import { useTranslation } from 'react-i18next';
import { Box } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { requestWorld } from '@/lib/world/open';
import { clearFlat } from '@/lib/world/where';

/**
 * The way back into the world on a feed page the reader has read flat (docs/world.md). Hidden under 1024px
 * (`max-lg:hidden`, Tailwind's `lg` is 64rem), where the world does not open (`worldAvailable`, lib/world/open.ts).
 */
export function WorldButton() {
  const { t } = useTranslation('feed');
  return (
    <Button
      variant="ghost"
      size="sm"
      className="world-button max-lg:hidden"
      // The `~` shortcut's label (lib/shortcuts/registry.ts) is declared here, where the extractor can see it.
      title={t('world-shortcut', { defaultValue: 'Open this page in 3D' })}
      onClick={() => {
        clearFlat(window.location.pathname);
        requestWorld('open');
      }}
    >
      <Box aria-hidden />
      {t('world-open', { defaultValue: 'Open in 3D' })}
      <kbd className="t-meta">~</kbd>
    </Button>
  );
}
