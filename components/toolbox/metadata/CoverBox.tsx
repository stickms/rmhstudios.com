import { useEffect, useRef, useState, type DragEvent } from 'react';
import { ClipboardPaste, Crop, Download, Image as ImageIcon, ImagePlus, MoreHorizontal, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { MenuItem } from '@/components/ui/menu';
import { cn } from '@/lib/utils';
import { downloadBlob } from '@/lib/shared/download';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { imageSize } from '@/lib/toolbox/metadata/bytes';
import type { Picture } from '@/lib/toolbox/metadata/types';
import { IconButton } from '@/components/ui/icon-button';
import { usePasteButton } from '../use-file-paste';
import { pictureBlob, pictureName } from './cover-image';

/** An address for a picture's bytes, let go when the picture changes or leaves the page. */
export function useBlobUrl(blob: Blob | undefined): string | undefined {
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    if (!blob) return setUrl(undefined);
    const next = URL.createObjectURL(blob);
    setUrl(next);
    return () => URL.revokeObjectURL(next);
  }, [blob]);
  return url;
}

export function usePictureUrl(picture: Picture | undefined): string | undefined {
  const [blob, setBlob] = useState<Blob>();
  const data = picture?.data;
  const mime = picture?.mime;
  useEffect(() => setBlob(data && mime ? pictureBlob({ data, mime }) : undefined), [data, mime]);
  return useBlobUrl(blob);
}

/** A small picture beside a row. A kind the browser cannot draw shows a plain mark. */
export function Thumb({ picture, blob, className }: { picture?: Picture | undefined; blob?: Blob | undefined; className?: string }) {
  const fromPicture = usePictureUrl(picture);
  const fromBlob = useBlobUrl(blob);
  const url = fromPicture ?? fromBlob;
  const [broken, setBroken] = useState<string>();
  return (
    <span className={cn('flex shrink-0 items-center justify-center overflow-hidden rounded-site-sm bg-site-bg-subtle text-site-text-muted', className ?? 'size-10')} aria-hidden>
      {url && broken !== url ? <img src={url} alt="" loading="lazy" className="size-full object-cover" onError={() => setBroken(url)} /> : <ImageIcon className="size-4" />}
    </span>
  );
}

/**
 * The cover: what is there now, and every way to change it. Press it, drop a picture on it, or paste one while it has
 * the focus. With several files it says when their covers differ, and a new one goes on all of them.
 */
export function CoverBox({
  covers,
  without,
  count,
  readOnly = false,
  note,
  onFile,
  onRemove,
  onSquare,
}: {
  covers: readonly Picture[];
  /** How many of the files have none. */
  without: number;
  count: number;
  /** A picture that stands for the file and cannot be changed. */
  readOnly?: boolean;
  /** Said under it, in place of its size. */
  note?: string | undefined;
  onFile?: (file: Blob) => void;
  onRemove?: () => void;
  onSquare?: (cover: Picture) => void;
}) {
  const { t } = useTranslation('toolbox');
  const input = useRef<HTMLInputElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [over, setOver] = useState(false);
  const cover = covers[0];
  const url = usePictureUrl(cover);
  const size = cover ? imageSize(cover.data) : null;

  const take = (files: Iterable<File> | undefined) => {
    const file = [...(files ?? [])].find((f) => f.type.startsWith('image/'));
    if (file) onFile?.(file);
    return Boolean(file);
  };
  const pasting = usePasteButton(take, 'image/*');
  const pick = (act: () => void) => () => {
    setOpen(false);
    act();
  };
  const status =
    note ??
    (covers.length > 1
      ? t('md-covers-differ', { count: covers.length, defaultValue_one: '{{count}} cover', defaultValue_other: '{{count}} different covers' })
      : cover && without > 0
        ? t('md-covers-missing', { count: without, defaultValue_one: '{{count}} file has no cover', defaultValue_other: '{{count}} files have no cover' })
        : cover
          ? // The figures keep their order in a right-to-left line.
            '\u2066' + [size && `${size.width} × ${size.height}`, formatBytes(cover.data.length)].filter(Boolean).map((x) => String(x).replace(/ /g, '\u00a0')).join(', ') + '\u2069'
          : count > 1
            ? t('md-cover-goes-on-all', { defaultValue: 'Goes on all of them' })
            : '');

  const face = url ? (
    <img src={url} alt="" className="size-full object-contain" />
  ) : (
    <span className="flex flex-col items-center gap-2 text-site-text-muted">
      <ImagePlus className="size-6" aria-hidden />
      {t('md-cover-add', { defaultValue: 'Add a cover' })}
    </span>
  );
  if (readOnly) {
    return (
      <figure className="flex w-36 shrink-0 flex-col gap-2">
        <div className="flex h-36 w-36 items-center justify-center overflow-hidden rounded-site bg-site-bg-subtle">{url ? face : <ImageIcon className="size-6 text-site-text-muted" aria-hidden />}</div>
        {status && <figcaption className="t-meta">{status}</figcaption>}
      </figure>
    );
  }

  return (
    <div
      className="flex w-36 shrink-0 flex-col gap-2"
      onDragEnter={(e: DragEvent) => {
        e.preventDefault();
        setOver(true);
      }}
      onDragOver={(e: DragEvent) => e.preventDefault()}
      onDragLeave={(e: DragEvent) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(false);
      }}
      onDrop={(e: DragEvent) => {
        e.preventDefault();
        setOver(false);
        take(e.dataTransfer.files);
      }}
      onPaste={(e) => {
        // The page itself takes pasted files as files to edit. Here a picture is a cover.
        if (take(e.clipboardData.files)) e.nativeEvent.stopPropagation();
      }}
    >
      <Button
        className={cn('w-36 overflow-hidden whitespace-normal', !url && 'border-dashed', over && 'outline-2 outline-offset-2 outline-site-text')}
        // A picture's frame: the site gives its buttons round ends, padding and a height.
        style={{ height: 144, padding: 0, borderRadius: 'var(--site-radius)' }}
        aria-label={cover ? t('md-cover-replace', { defaultValue: 'Replace the cover' }) : t('md-cover-add', { defaultValue: 'Add a cover' })}
        onClick={() => input.current?.click()}
      >
        {face}
      </Button>
      <Input
        ref={input}
        type="file"
        accept="image/*"
        tabIndex={-1}
        aria-hidden
        className="sr-only"
        onChange={(e) => {
          take(e.target.files ?? undefined);
          e.target.value = '';
        }}
      />
      <div className="flex min-h-9 items-center justify-between gap-1">
        <span className="t-meta" role="status">
          {over ? t('md-cover-drop', { defaultValue: 'Drop to use as the cover' }) : status}
        </span>
        {cover && (
          <Button
            ref={trigger}
            variant="ghost"
            size="icon-sm"
            aria-haspopup="menu"
            aria-expanded={open}
            aria-label={t('md-cover-menu', { defaultValue: 'Cover actions' })}
            onClick={() => setOpen((now) => !now)}
          >
            <MoreHorizontal aria-hidden />
          </Button>
        )}
        {!cover && pasting.shown && <IconButton icon={ClipboardPaste} label={t('md-picture-paste', { defaultValue: 'Paste a picture' })} onClick={() => void pasting.paste()} />}
      </div>
      {cover && (
        <AnchoredMenu open={open} onClose={() => setOpen(false)} anchorRef={trigger} align="start" label={t('md-cover-menu', { defaultValue: 'Cover actions' })} className="w-56">
          {pasting.shown && (
            <MenuItem icon={ClipboardPaste} onSelect={pick(() => void pasting.paste())}>
              {t('md-picture-paste', { defaultValue: 'Paste a picture' })}
            </MenuItem>
          )}
          {covers.length > 1 && (
            <MenuItem icon={ImagePlus} onSelect={pick(() => onFile?.(pictureBlob(cover)))}>
              {t('md-cover-use-this', { defaultValue: 'Use this one on all' })}
            </MenuItem>
          )}
          {covers.length === 1 && size && size.width !== size.height && (
            <MenuItem icon={Crop} onSelect={pick(() => onSquare?.(cover))}>
              {t('md-cover-square', { defaultValue: 'Crop to a square' })}
            </MenuItem>
          )}
          <MenuItem icon={Download} onSelect={pick(() => downloadBlob(pictureBlob(cover), pictureName(cover)))}>
            {t('md-cover-save', { defaultValue: 'Save the picture' })}
          </MenuItem>
          <MenuItem icon={Trash2} tone="danger" onSelect={pick(() => onRemove?.())}>
            {t('md-cover-remove', { defaultValue: 'Remove the cover' })}
          </MenuItem>
        </AnchoredMenu>
      )}
    </div>
  );
}
