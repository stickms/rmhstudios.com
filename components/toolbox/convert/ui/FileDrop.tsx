import { useEffect, useId, useState, type DragEvent } from 'react';
import { Upload } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { cn } from '@/lib/utils';

/**
 * Where files come in: a file field (keyboard and screen reader), the whole area as a drop target, and pasting a file
 * anywhere on the page. The area is a dashed rule, not a box; dragging over it draws the focus ring's outline, so the
 * state is a line and not a colour alone.
 */
export function FileDrop({
  label,
  hint,
  accept,
  multiple = true,
  onFiles,
}: {
  label: string;
  hint: string;
  accept?: string;
  multiple?: boolean;
  onFiles: (files: File[]) => void;
}) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const [over, setOver] = useState(false);

  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      // Leave pastes into a text field alone.
      const target = event.target as HTMLElement | null;
      if (target?.closest('input:not([type="file"]), textarea, [contenteditable="true"]')) return;
      const files = Array.from(event.clipboardData?.files ?? []);
      if (files.length) {
        event.preventDefault();
        onFiles(multiple ? files : files.slice(0, 1));
      }
    };
    window.addEventListener('paste', onPaste);
    return () => window.removeEventListener('paste', onPaste);
  }, [onFiles, multiple]);

  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    setOver(false);
    const files = Array.from(event.dataTransfer.files);
    if (files.length) onFiles(multiple ? files : files.slice(0, 1));
  };

  return (
    <div
      onDragEnter={(e) => {
        e.preventDefault();
        setOver(true);
      }}
      onDragOver={(e) => e.preventDefault()}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(false);
      }}
      onDrop={onDrop}
      className={cn(
        'flex flex-col items-center gap-3 rounded-site border border-dashed border-site-border px-4 py-8 text-center',
        over && 'outline-2 outline-offset-2 outline-site-text',
      )}
    >
      <Upload className="size-6 text-site-text-muted" aria-hidden />
      <Label htmlFor={id} className="t-body font-semibold">
        {label}
      </Label>
      <p className="t-meta max-w-md">{hint}</p>
      <Input
        id={id}
        type="file"
        multiple={multiple}
        accept={accept}
        className="max-w-sm"
        onChange={(e) => {
          const files = Array.from(e.target.files ?? []);
          if (files.length) onFiles(files);
          e.target.value = '';
        }}
      />
      <p className="t-meta" aria-live="polite">
        {over
          ? t('fc-drop-release', { defaultValue: 'Drop to add' })
          : t('fc-drop-paste', { defaultValue: 'You can also drop files here or paste them.' })}
      </p>
    </div>
  );
}
