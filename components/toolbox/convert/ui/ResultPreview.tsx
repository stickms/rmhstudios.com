import { useEffect, useMemo, useState } from 'react';
import { Copy, Share2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { toast } from '@/lib/toast';
import { TARGETS } from '@/lib/toolbox/convert/formats';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { canShareFile, clipboardRoute, copyResult, setDragOut, shareResult } from '../share';
import type { QueueItem, QueueResult } from '../use-file-queue';

/** The most text a data result shows: the rest is in the file. */
const TEXT_PREVIEW_CHARS = 20_000;

/** Chromium is the browser that saves a file dragged out of the page (`setDragOut`). */
const dragsOut = () => typeof navigator !== 'undefined' && 'userAgentData' in navigator;

function useObjectUrl(file: File | null): string | null {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (!file) return;
    const next = URL.createObjectURL(file);
    setUrl(next);
    return () => URL.revokeObjectURL(next);
  }, [file]);
  return file ? url : null;
}

function TextPreview({ result }: { result: QueueResult }) {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void fetch(result.url)
      .then((r) => r.text())
      .then((full) => live && setText(full.length > TEXT_PREVIEW_CHARS ? `${full.slice(0, TEXT_PREVIEW_CHARS)}\n…` : full));
    return () => {
      live = false;
    };
  }, [result.url]);
  if (text == null) return null;
  return (
    <pre
      dir="ltr"
      aria-label={t('fc-preview-text', { defaultValue: 'The converted text' })}
      className="max-h-72 overflow-auto whitespace-pre-wrap break-all border-y border-site-border py-2 text-left font-mono text-xs"
    >
      {text}
    </pre>
  );
}

/**
 * A finished file, shown: a picture beside the one it came from (so a compressed photo can be checked for loss), a
 * video, sound or GIF played, a data file as its text. Below it, ways to use the file without downloading it: copy it
 * (a still picture is copied as a PNG where the browser takes nothing else), share it, or drag it out of the page.
 */
export function ResultPreview({ item }: { item: QueueItem }) {
  const { t } = useTranslation('toolbox');
  const result = item.result!;
  const output = TARGETS[item.target].output;
  const visualIn = (item.kind === 'image' || item.kind === 'animation') && !item.sources;
  const showBefore = visualIn && (output === 'image' || output === 'animation');
  const before = useObjectUrl(showBefore ? item.file : null);
  const [unplayable, setUnplayable] = useState(false);
  // The size a picture came out at, so a resize or a crop can be checked by eye.
  const [pixels, setPixels] = useState<{ width: number; height: number } | null>(null);
  const route = useMemo(() => clipboardRoute(result.type, output === 'image'), [result.type, output]);
  const [share, setShare] = useState(false);
  const [drag, setDrag] = useState(false);
  // The browser's abilities are read after hydration, so the server and the first render agree.
  useEffect(() => {
    setShare(canShareFile(result));
    setDrag(dragsOut());
  }, [result]);

  if (output === 'frames') return null;

  const copy = async () => {
    try {
      await copyResult(result, route);
      toast.success(
        route === 'png'
          ? t('fc-copied-png', { defaultValue: 'Copied as a PNG. Paste it anywhere that takes a picture.' })
          : route === 'text'
            ? t('fc-copied-text', { defaultValue: 'Copied the text.' })
            : t('fc-copied-file', { defaultValue: 'Copied. Paste it anywhere that takes a picture.' }),
      );
    } catch {
      toast.error(t('fc-copy-failed', { defaultValue: 'The browser would not copy this file. Download it instead.' }));
    }
  };
  const doShare = async () => {
    try {
      await shareResult(result);
    } catch {
      toast.error(t('fc-share-failed', { defaultValue: 'This file could not be shared. Download it instead.' }));
    }
  };

  const after = (() => {
    switch (output) {
      case 'video':
        return (
          <video
            src={result.url}
            controls
            playsInline
            preload="metadata"
            className="max-h-[50vh] w-full rounded-site"
            onError={() => setUnplayable(true)}
          />
        );
      case 'audio':
        return <audio src={result.url} controls preload="metadata" className="w-full" onError={() => setUnplayable(true)} />;
      case 'data':
        return <TextPreview result={result} />;
      default:
        return (
          <img
            src={result.url}
            alt={t('fc-preview-after-alt', { defaultValue: 'The finished file' })}
            className="max-h-[50vh] max-w-full rounded-site"
            onLoad={(e) => setPixels({ width: e.currentTarget.naturalWidth, height: e.currentTarget.naturalHeight })}
            onError={() => setUnplayable(true)}
          />
        );
    }
  })();

  const timed = output === 'video' || output === 'audio' || output === 'animation';

  return (
    <div className="flex flex-col gap-3">
      <div className={showBefore ? 'grid items-start gap-4 sm:grid-cols-2' : 'flex flex-col'}>
        {showBefore && before && (
          <figure className="flex min-w-0 flex-col gap-2">
            <img src={before} alt={t('fc-preview-before-alt', { defaultValue: 'The original file' })} className="max-h-[50vh] max-w-full self-start rounded-site" />
            <figcaption className="t-meta">{t('fc-preview-before', { defaultValue: 'Before · {{size}}', size: formatBytes(item.file.size) })}</figcaption>
          </figure>
        )}
        <figure className="flex min-w-0 flex-col gap-2">
          {/* Dragging the finished file out of the page saves it where it lands (Chromium); a picture drags as itself anyway. */}
          <div draggable={drag} onDragStart={drag ? (e) => setDragOut(e, result) : undefined} className="min-w-0 self-stretch">
            {after}
          </div>
          {(showBefore || pixels) && (
            <figcaption className="t-meta">
              {showBefore && t('fc-preview-after', { defaultValue: 'After · {{size}}', size: formatBytes(result.size) })}
              {showBefore && pixels && ' · '}
              {pixels && <span dir="ltr">{t('fc-preview-size', { defaultValue: '{{width}} × {{height}} px', width: pixels.width, height: pixels.height })}</span>}
            </figcaption>
          )}
        </figure>
      </div>
      {unplayable && (
        <p className="t-meta">{t('fc-preview-unplayable', { defaultValue: 'This browser cannot play this format, but the file is fine. Download it to open it elsewhere.' })}</p>
      )}

      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        {route !== 'none' && (
          <Button size="sm" variant="default" onClick={() => void copy()}>
            <Copy aria-hidden />
            {route === 'png'
              ? t('fc-copy-png', { defaultValue: 'Copy as PNG' })
              : route === 'text'
                ? t('fc-copy-text', { defaultValue: 'Copy the text' })
                : t('fc-copy-file', { defaultValue: 'Copy' })}
          </Button>
        )}
        {share && (
          <Button size="sm" variant="default" onClick={() => void doShare()}>
            <Share2 aria-hidden />
            {t('fc-share', { defaultValue: 'Share' })}
          </Button>
        )}
        <p className="t-meta text-site-text-muted">
          {route === 'none' && timed
            ? share
              ? t('fc-copy-none-share', { defaultValue: 'Browsers cannot put a video, GIF or sound on the clipboard, so share it or download it.' })
              : drag
                ? t('fc-copy-none-drag', { defaultValue: 'Browsers cannot put a video, GIF or sound on the clipboard. Drag it out of the page to save it, or download it.' })
                : t('fc-copy-none', { defaultValue: 'Browsers cannot put a video, GIF or sound on the clipboard, so download it.' })
            : route === 'png'
              ? t('fc-copy-png-hint', { defaultValue: 'The clipboard takes pictures as PNG, so the copy is a PNG of the same picture.' })
              : null}
        </p>
      </div>
    </div>
  );
}
