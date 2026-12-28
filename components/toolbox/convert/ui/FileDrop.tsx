import { useId, useRef, useState, type DragEvent } from 'react';
import { Plus, Upload } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Input } from '@/components/ui/input';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { PasteFilesButton } from '../../PasteFilesButton';
import { useFilePaste, usePasteButton } from '../../use-file-paste';

/**
 * Where files come in: a file field (keyboard and screen reader), the whole area as a drop target, pasting a file
 * anywhere on the page, and on a phone or tablet a Paste button. The area is a dashed rule, not a box; dragging over it draws the focus ring's outline, so the
 * state is a line and not a colour alone.
 */
export function FileDrop({
  label,
  hint,
  accept,
  multiple = true,
  onFiles,
  onDropData,
  onChoose,
  buttonLabel,
  addLabel,
  compact = false,
}: {
  label: string;
  hint: string;
  /** The button that opens the file picker. */
  buttonLabel: string;
  /** The button's words once files are in, in the compact form ("Add more files"). */
  addLabel?: string;
  /** Files are in: a one-line bar that still takes drops, so the list leads the page. */
  compact?: boolean;
  accept?: string;
  multiple?: boolean;
  onFiles: (files: File[]) => void;
  /** Takes a drop as it came, for a tool that also reads folders. `onFiles` still gets chosen and pasted files. */
  onDropData?: (data: DataTransfer) => void;
  /** Opens the tool's own file picker. It returns false when it has none, and the file field opens. */
  onChoose?: () => boolean;
}) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const [over, setOver] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  const takePasted = (files: File[]) => onFiles(multiple ? files : files.slice(0, 1));
  useFilePaste(takePasted);
  const pasting = usePasteButton(takePasted, accept);

  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    setOver(false);
    if (onDropData) return onDropData(event.dataTransfer);
    const files = Array.from(event.dataTransfer.files);
    if (files.length) onFiles(multiple ? files : files.slice(0, 1));
  };

  const choose = () => {
    if (!onChoose?.()) input.current?.click();
  };
  const dropProps = {
    onDragEnter: (e: DragEvent) => {
      e.preventDefault();
      setOver(true);
    },
    onDragOver: (e: DragEvent) => e.preventDefault(),
    onDragLeave: (e: DragEvent) => {
      if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(false);
    },
    onDrop,
  };
  // The native file field stays in the page for forms and assistive technology's sake, but the visible control is a
  // Button: the browser's own "Choose Files / No file chosen" box reads as unfinished and cannot be translated.
  const field = (
    <Input
      ref={input}
      id={id}
      type="file"
      multiple={multiple}
      accept={accept}
      tabIndex={-1}
      aria-hidden
      className="sr-only"
      onChange={(e) => {
        const files = Array.from(e.target.files ?? []);
        if (files.length) onFiles(files);
        e.target.value = '';
      }}
    />
  );
  const status = (
    <span className="sr-only" aria-live="polite">
      {over ? t('fc-drop-release', { defaultValue: 'Drop to add' }) : ''}
    </span>
  );

  if (compact) {
    return (
      <div
        {...dropProps}
        className={cn(
          'flex flex-wrap items-center gap-x-4 gap-y-2 border-y border-dashed border-site-border py-3',
          over && 'outline-2 outline-offset-2 outline-site-text',
        )}
      >
        <Button onClick={choose}>
          <Plus aria-hidden />
          {addLabel ?? buttonLabel}
        </Button>
        <PasteFilesButton pasting={pasting} />
        {(over || !pasting.shown) && (
          <span className="t-meta">
            {over
              ? t('fc-drop-release', { defaultValue: 'Drop to add' })
              : t('fc-drop-compact', { defaultValue: 'or drop or paste them here' })}
          </span>
        )}
        {field}
        {status}
      </div>
    );
  }

  return (
    <div
      {...dropProps}
      className={cn(
        'flex flex-col items-center gap-3 rounded-site border border-dashed border-site-border px-4 py-10 text-center',
        over && 'outline-2 outline-offset-2 outline-site-text',
      )}
    >
      <Upload className="size-7 text-site-text-muted" aria-hidden />
      <p className="t-body font-semibold">{label}</p>
      <p className="t-meta max-w-md">{hint}</p>
      <div className="flex flex-wrap items-center justify-center gap-3">
        <Button variant="primary" onClick={choose}>
          {buttonLabel}
        </Button>
        <PasteFilesButton pasting={pasting} />
      </div>
      {(over || !pasting.shown) && (
        <p className="t-meta">
          {over
            ? t('fc-drop-release', { defaultValue: 'Drop to add' })
            : t('fc-drop-paste', { defaultValue: 'You can also drop files here or paste them.' })}
        </p>
      )}
      {field}
      {status}
    </div>
  );
}
