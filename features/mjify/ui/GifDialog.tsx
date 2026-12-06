import { useTranslation } from 'react-i18next';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { ProgressRow } from './ProgressRow';

interface GifDialogProps {
  open: boolean;
  frames: number;
  total: number;
  onCancel: () => void;
}

export function GifDialog({ open, frames, total, onCancel }: GifDialogProps) {
  const { t } = useTranslation('mjify');
  const label = t('gif.recording', { defaultValue: 'Recording GIF…' });
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onCancel()}>
      <DialogContent hideClose>
        <DialogHeader>
          <DialogTitle>{label}</DialogTitle>
          <DialogDescription>
            {t('gif.description', { defaultValue: 'The file downloads when it is ready.' })}
          </DialogDescription>
        </DialogHeader>
        <ProgressRow
          label={label}
          percent={total > 0 ? (frames / total) * 100 : 0}
          cancelLabel={t('cancel', { defaultValue: 'Cancel' })}
          onCancel={onCancel}
          testId="mjify-gif-progress"
        />
      </DialogContent>
    </Dialog>
  );
}
