import { ClipboardPaste } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import type { PasteButton } from './use-file-paste';

/** "Paste", beside a tool's file button on a phone or tablet. Draws nothing elsewhere (see `usePasteButton`). */
export function PasteFilesButton({ pasting }: { pasting: PasteButton }) {
  const { t } = useTranslation('toolbox');
  if (!pasting.shown) return null;
  return (
    <Button onClick={() => void pasting.paste()}>
      <ClipboardPaste aria-hidden />
      {t('sd-paste', { defaultValue: 'Paste' })}
    </Button>
  );
}
