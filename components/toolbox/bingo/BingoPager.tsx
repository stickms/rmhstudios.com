import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/ui/icon-button';

/** Previous and next card, with where you are between them. */
export function BingoPager({
  index,
  count,
  onChange,
  children,
}: {
  index: number;
  count: number;
  onChange: (index: number) => void;
  children?: ReactNode;
}) {
  const { t } = useTranslation('toolbox');
  return (
    <div className="flex flex-wrap items-center gap-2">
      <IconButton
        label={t('bingo-prev', { defaultValue: 'Previous card' })}
        disabled={index <= 0}
        onClick={() => onChange(index - 1)}
      >
        <ChevronLeft aria-hidden className="rtl:rotate-180" />
      </IconButton>
      <span className="t-body tabular-nums" aria-live="polite">
        {t('bingo-card-of', { defaultValue: 'Card {{n}} of {{total}}', n: index + 1, total: count })}
      </span>
      <IconButton
        label={t('bingo-next', { defaultValue: 'Next card' })}
        disabled={index >= count - 1}
        onClick={() => onChange(index + 1)}
      >
        <ChevronRight aria-hidden className="rtl:rotate-180" />
      </IconButton>
      {children}
    </div>
  );
}
