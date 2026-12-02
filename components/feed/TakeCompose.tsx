import { Check, Scale, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';

/**
 * X6 composer pieces. "Mark as a take" lives in the composer's (+) menu, and an
 * active take shows as a removable chip under the text — the same pair the
 * content-warning toggle uses, so it reads as a sibling of that control.
 */

export function TakeMenuItem({ active, onToggle }: { active: boolean; onToggle: () => void }) {
  const { t } = useTranslation('f-feed-plus');
  return (
    <button
      type="button"
      onClick={onToggle}
      aria-pressed={active}
      className="flex items-center gap-2 w-full px-3 py-2 text-sm text-site-text hover:bg-site-surface-hover transition-colors"
    >
      <Scale className={`w-4 h-4 ${active ? 'text-site-accent' : 'text-site-text-muted'}`} />
      <span className="flex-1 text-left">{t('take-menu', { defaultValue: 'Mark as a take' })}</span>
      {active && <Check className="w-4 h-4 text-site-accent" />}
    </button>
  );
}

export function TakeChip({ onRemove }: { onRemove: () => void }) {
  const { t } = useTranslation('f-feed-plus');
  return (
    <div className="mt-2 flex flex-wrap items-center gap-2">
      <Button variant="default" size="xs" className="rounded-full" onClick={onRemove}>
        <Scale className="h-3.5 w-3.5" aria-hidden />
        <span>{t('take-chip', { defaultValue: 'Take' })}</span>
        <X className="h-3 w-3" aria-hidden />
        <span className="sr-only">{t('take-chip-remove', { defaultValue: 'Remove take' })}</span>
      </Button>
    </div>
  );
}
