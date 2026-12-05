import { History } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { ComposeDraft } from '@/hooks/useComposeDraft';
import { Button } from '@/components/ui/button';

/** Offers back an unsent draft found in storage when an empty composer mounts. */
export function DraftRestoreBanner({
  draft,
  onRestore,
  onDiscard,
}: {
  draft: ComposeDraft;
  onRestore: () => void;
  onDiscard: () => void;
}) {
  const { t } = useTranslation('feed');
  return (
    <div className="mb-3 flex items-center gap-2 py-2">
      <History className="h-4 w-4 shrink-0 text-site-accent" aria-hidden />
      <p className="min-w-0 flex-1 truncate text-xs text-site-text-muted">
        {t('draft-restore-prompt', { defaultValue: 'You have an unsent draft:' })}
        {''}
        <span dir="auto" className="text-site-text">{draft.content}</span>
      </p>
      <Button variant="ghost" size="xs" onClick={onRestore}>
        {t('draft-restore', { defaultValue: 'Restore' })}
      </Button>
      <Button variant="ghost" size="xs" onClick={onDiscard}>
        {t('draft-discard', { defaultValue: 'Discard' })}
      </Button>
    </div>
  );
}
