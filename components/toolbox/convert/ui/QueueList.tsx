import { useEffect, useId, useState } from 'react';
import { Crop as CropIcon, Download, Eye, EyeOff, FileAudio, FileImage, FileJson, FileVideo, ImagePlay, RotateCcw, Scissors, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { IconButton } from '@/components/ui/icon-button';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { NumberField } from '@/components/toolbox/fields';
import { TARGETS, targetGroups, type TargetId } from '@/lib/toolbox/convert/formats';
import { COMBINE_TARGETS, SOUNDTRACK_TARGETS } from '@/lib/toolbox/convert/ffmpeg-args';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { sameFormatTarget } from '@/lib/toolbox/convert/size-target';
import { formatClock } from '@/lib/toolbox/convert/settings';
import { isFullCrop } from '@/lib/toolbox/convert/crop';
import { cn } from '@/lib/utils';
import { canEncode } from '../canvas-engine';
import { failureText, groupLabel, kindLabel, stageLabel } from '../copy';
import { downloadResult, type FileQueue, type QueueItem } from '../use-file-queue';
import { ClipEditor } from './ClipEditor';
import { CropEditor } from './CropEditor';
import { ResultPreview } from './ResultPreview';

/**
 * What the converter printed before it stopped, for someone reporting the problem or checking a file. It stays on this
 * device: nothing here is sent anywhere.
 */
export function FailureDetail({ detail }: { detail: string }) {
  const { t } = useTranslation('toolbox');
  return (
    <details className="group">
      <summary className="t-meta inline-flex min-h-11 cursor-pointer items-center gap-1 text-site-text-muted underline underline-offset-4 hover:text-site-text">
        <span className="group-open:hidden">{t('fc-detail-show', { defaultValue: 'Show the technical details' })}</span>
        <span className="hidden group-open:inline">{t('fc-detail-hide', { defaultValue: 'Hide the technical details' })}</span>
      </summary>
      <div className="mt-1 grid gap-2">
        <pre dir="ltr" className="max-h-48 overflow-auto whitespace-pre-wrap text-left break-all border-y border-site-border py-2 font-mono text-xs text-site-text-muted">
          {detail}
        </pre>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <CopyButton value={detail} size="sm">
            {t('fc-detail-copy', { defaultValue: 'Copy the details' })}
          </CopyButton>
          <span className="t-meta text-site-text-muted">{t('fc-detail-local', { defaultValue: 'These lines stay on this device unless you copy them.' })}</span>
        </div>
      </div>
    </details>
  );
}

const KIND_ICON = { video: FileVideo, audio: FileAudio, animation: ImagePlay, image: FileImage, data: FileJson } as const;

/** The picture formats this browser's canvas cannot write, so the list leaves them out. */
export function useUnwritable(): ReadonlySet<TargetId> {
  const [missing, setMissing] = useState<ReadonlySet<TargetId>>(new Set());
  useEffect(() => {
    void Promise.all([canEncode('image/webp'), canEncode('image/avif')]).then(([webp, avif]) => {
      const next = new Set<TargetId>();
      if (!webp) next.add('webp');
      if (!avif) next.add('avif');
      setMissing(next);
    });
  }, []);
  return missing;
}

/** A thin bar for a running file. Without a known fraction it shows the stage in words only. */
export function ProgressBar({ value, label }: { value: number | null; label: string }) {
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value == null ? undefined : Math.round(value * 100)}
      className="h-1.5 w-full overflow-hidden rounded-full bg-site-border"
    >
      {value != null && <div className="h-full bg-site-accent" style={{ width: `${Math.max(2, value * 100)}%` }} />}
    </div>
  );
}

export interface RowFeatures {
  /** Choose the output format. */
  target: boolean;
  /** Clip the file (time-based media). */
  clip: boolean;
  /** Fit the file under a size. */
  size: boolean;
  /** Crop the frame (pictures, GIFs and video). */
  crop?: boolean;
}

/** A small picture of a still image in the queue, in place of its kind's icon. */
function Thumbnail({ file }: { file: File }) {
  const [url, setUrl] = useState<string | null>(null);
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    const next = URL.createObjectURL(file);
    setUrl(next);
    return () => URL.revokeObjectURL(next);
  }, [file]);
  if (!url || broken) return <FileImage className="mt-0.5 size-5 shrink-0 text-site-text-muted" aria-hidden />;
  return (
    <img
      src={url}
      alt=""
      decoding="async"
      loading="lazy"
      onError={() => setBroken(true)}
      className="size-11 shrink-0 rounded-site border border-site-border object-cover"
    />
  );
}

export function StatusLine({ item }: { item: QueueItem }) {
  const { t } = useTranslation('toolbox');
  switch (item.status) {
    case 'ready':
      return <span>{t('fc-status-ready', { defaultValue: 'Ready' })}</span>;
    case 'waiting':
      return <span>{t('fc-status-waiting', { defaultValue: 'Waiting' })}</span>;
    case 'cancelled':
      return <span>{t('fc-status-cancelled', { defaultValue: 'Cancelled' })}</span>;
    case 'running': {
      const p = item.progress;
      const elapsed = item.startedAt ? (Date.now() - item.startedAt) / 1000 : 0;
      const left = p != null && p > 0.03 && p < 1 ? (elapsed * (1 - p)) / p : null;
      return (
        <span>
          {stageLabel(t, item.stage, item.attempt)}
          {p != null && ` · ${Math.round(p * 100)}%`}
          {left != null && ` · ${t('fc-time-left', { defaultValue: 'about {{time}} left', time: formatClock(left) })}`}
        </span>
      );
    }
    case 'done': {
      const r = item.result!;
      const before = item.sources ? item.sources.reduce((s, f) => s + f.size, 0) : item.file.size;
      const change = Math.round((1 - r.size / Math.max(1, before)) * 100);
      // The change in words, not a sign alone: "40% smaller" reads at a glance, "−40%" has to be decoded.
      const changeText =
        item.sources || change === 0
          ? ''
          : change > 0
            ? t('fc-smaller', { defaultValue: '{{n}}% smaller', n: change })
            : t('fc-larger', { defaultValue: '{{n}}% larger', n: -change });
      return (
        <span>
          {r.kept
            ? t('fc-status-kept', {
                defaultValue: 'Already as small as it gets, so the original is kept · {{size}}',
                size: formatBytes(r.size),
              })
            : changeText
              ? t('fc-status-done-change', { defaultValue: 'Done · {{size}}, {{change}}', size: formatBytes(r.size), change: changeText })
              : t('fc-status-done-size', { defaultValue: 'Done · {{size}}', size: formatBytes(r.size) })}
          {r.overSize && item.maxBytes && (
            <span className="block text-site-danger">
              {t('fc-over-size', { defaultValue: 'Could not get under {{size}}. This is the smallest it made.', size: formatBytes(item.maxBytes) })}
            </span>
          )}
        </span>
      );
    }
    case 'failed':
      return <span className="text-site-danger">{failureText(t, item.error)}</span>;
  }
}

function TargetSelect({ item, onChange, unwritable }: { item: QueueItem; onChange: (target: TargetId) => void; unwritable: ReadonlySet<TargetId> }) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const groups = item.soundtrack
    ? [{ key: 'video' as const, targets: [...SOUNDTRACK_TARGETS] }]
    : item.sources
    ? [{ key: 'animation' as const, targets: [...COMBINE_TARGETS] }]
    : targetGroups(item.kind);
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{t('fc-save-as', { defaultValue: 'Save as' })}</Label>
      <Select id={id} value={item.target} onChange={(e) => onChange(e.target.value as TargetId)} disabled={item.status === 'running'}>
        {groups.map((group) => (
          <optgroup key={group.key} label={groupLabel(t, group.key)}>
            {group.targets
              .filter((id2) => !unwritable.has(id2))
              .map((target) => (
                <option key={target} value={target}>
                  {TARGETS[target].label}
                </option>
              ))}
          </optgroup>
        ))}
      </Select>
    </div>
  );
}

/** One file in the queue: what it is, what it becomes, how far it has got, and its result. */
export function QueueRow({
  item,
  queue,
  features,
  unwritable,
  previewOpenAtFirst = true,
}: {
  item: QueueItem;
  queue: FileQueue;
  features: RowFeatures;
  unwritable: ReadonlySet<TargetId>;
  /** Whether a finished file shows its preview before the visitor asks. */
  previewOpenAtFirst?: boolean;
}) {
  const { t } = useTranslation('toolbox');
  const [clipOpen, setClipOpen] = useState(false);
  const [cropOpen, setCropOpen] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(previewOpenAtFirst);
  const [sizeText, setSizeText] = useState(item.maxBytes ? String(item.maxBytes / 1e6) : '');
  const Icon = KIND_ICON[item.kind];
  const timed = item.kind === 'video' || item.kind === 'audio' || item.kind === 'animation';
  const output = TARGETS[item.target].output;
  const canSize = features.size && (!item.sources || item.soundtrack) && output !== 'frames' && output !== 'data' && item.target !== 'frame' && item.target !== 'ico';
  const locked = item.status === 'running';
  const same = sameFormatTarget(item.kind, item.file.name);
  const clipped = item.trim.start != null || item.trim.end != null;
  // A frame to crop: a picture, a GIF or a video, saved as something with a picture in it.
  const canCrop =
    Boolean(features.crop) && !item.sources && item.kind !== 'audio' && item.kind !== 'data' && output !== 'audio' && output !== 'data' && item.target !== 'ico';
  const cropped = canCrop && !item.fastCut && !isFullCrop(item.crop);
  const name = item.soundtrack
    ? t('fc-soundtrack-name', { defaultValue: 'Pictures with music ({{n}})', n: item.sources?.length ?? 1 })
    : item.sources ? t('fc-combined-name', { defaultValue: '{{n}} pictures in one animation', n: item.sources.length }) : item.file.name;

  useEffect(() => setSizeText(item.maxBytes ? String(item.maxBytes / 1e6) : ''), [item.maxBytes]);

  return (
    <li className="rule-row flex flex-col gap-3 py-3">
      <div className="flex items-start gap-3">
        {item.kind === 'image' && !item.sources ? <Thumbnail file={item.file} /> : <Icon className="mt-0.5 size-5 shrink-0 text-site-text-muted" aria-hidden />}
        <div className="min-w-0 flex-1">
          <p className="t-body truncate font-semibold" title={name}>
            {name}
          </p>
          <p className="t-meta">
            {kindLabel(t, item.kind)} · {formatBytes(item.sources ? item.sources.reduce((s, f) => s + f.size, 0) : item.file.size)}
            {typeof item.hdr === 'object' && ` · ${t('fc-hdr', { defaultValue: 'HDR' })}`}
            {clipped &&
              ` · ${t('fc-clipped', {
                defaultValue: 'clipped {{from}} to {{to}}',
                from: formatClock(item.trim.start ?? 0),
                to: item.trim.end != null ? formatClock(item.trim.end) : t('fc-clip-end-word', { defaultValue: 'end' }),
              })}`}
            {cropped && ` · ${t('fc-cropped', { defaultValue: 'cropped' })}`}
            {item.soundtrack && ` · ${formatClock(item.soundtrack.seconds)}`}
          </p>
          <p className={cn('t-meta mt-1', item.status === 'done' && 'text-site-text', item.status === 'failed' && 'text-site-danger')} aria-live="polite">
            <StatusLine item={item} />
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {item.status === 'done' && item.result && TARGETS[item.target].output !== 'frames' && (
            <IconButton
              icon={previewOpen ? EyeOff : Eye}
              label={previewOpen ? t('fc-preview-hide', { defaultValue: 'Hide the preview' }) : t('fc-preview-show', { defaultValue: 'Show the preview' })}
              aria-expanded={previewOpen}
              onClick={() => setPreviewOpen((o) => !o)}
            />
          )}
          {item.status === 'done' && item.result && (
            <>
              {/* A phone keeps the row's width for the result text: the icon alone, named for screen readers. */}
              <IconButton
                className="sm:hidden"
                icon={Download}
                label={t('fc-download-name', { defaultValue: 'Download {{name}}', name: item.result.name })}
                onClick={() => downloadResult(item.result!)}
              />
              <Button size="sm" className="max-sm:hidden" onClick={() => downloadResult(item.result!)}>
                <Download aria-hidden />
                {t('fc-download', { defaultValue: 'Download' })}
              </Button>
            </>
          )}
          {(item.status === 'failed' || item.status === 'cancelled') && (
            <IconButton icon={RotateCcw} label={t('fc-retry', { defaultValue: 'Try again' })} onClick={() => queue.start([item.id])} />
          )}
          <IconButton icon={X} label={t('fc-remove', { defaultValue: 'Remove {{name}}', name })} onClick={() => void queue.remove(item.id)} />
        </div>
      </div>
      {item.status === 'running' && <ProgressBar value={item.progress} label={stageLabel(t, item.stage, item.attempt)} />}
      {item.status === 'failed' && item.errorDetail && <FailureDetail detail={item.errorDetail} />}

      {(features.target || canSize || (features.clip && timed) || canCrop) && (
        <div className="grid grid-cols-2 items-end gap-3 sm:grid-cols-[1fr_1fr_auto_auto]">
          {features.target ? (
            <TargetSelect
              item={item}
              unwritable={unwritable}
              // Copying the streams only works into the file's own format, so a new format turns the fast cut off.
              onChange={(target) => queue.update(item.id, target === same ? { target } : { target, fastCut: false })}
            />
          ) : (
            <span />
          )}
          {canSize && !item.fastCut ? (
            <NumberField
              label={t('fc-max-size', { defaultValue: 'Max size (MB)' })}
              placeholder={t('fc-no-limit', { defaultValue: 'No limit' })}
              value={sizeText}
              min={0}
              step="any"
              onChange={(text) => {
                setSizeText(text);
                const mb = Number(text);
                queue.update(item.id, { maxBytes: text.trim() !== '' && mb > 0 ? Math.round(mb * 1e6) : null });
              }}
            />
          ) : (
            <span />
          )}
          {features.clip && timed && !item.sources && (
            <Button
              variant="default"
              className="col-span-2 justify-self-start sm:col-span-1"
              aria-expanded={clipOpen}
              onClick={() => setClipOpen((o) => !o)}
              disabled={locked}
            >
              <Scissors aria-hidden />
              {clipOpen ? t('fc-clip-done', { defaultValue: 'Close clip' }) : t('fc-clip', { defaultValue: 'Clip' })}
            </Button>
          )}
          {canCrop && (
            <Button
              variant="default"
              className="col-span-2 justify-self-start sm:col-span-1"
              aria-expanded={cropOpen}
              onClick={() => setCropOpen((o) => !o)}
              disabled={locked || item.fastCut}
            >
              <CropIcon aria-hidden />
              {cropOpen ? t('fc-crop-done', { defaultValue: 'Close crop' }) : t('fc-crop', { defaultValue: 'Crop' })}
            </Button>
          )}
        </div>
      )}

      {features.clip && clipOpen && timed && !locked && (
        <ClipEditor
          file={item.file}
          kind={item.kind}
          value={{ trim: item.trim, fastCut: item.fastCut }}
          allowFastCut={item.kind !== 'animation' && item.target === same}
          onChange={({ trim, fastCut }) => queue.update(item.id, { trim, fastCut })}
        />
      )}
      {canCrop && cropOpen && !locked && !item.fastCut && (
        <CropEditor file={item.file} kind={item.kind} value={item.crop} onChange={(crop) => queue.update(item.id, { crop })} />
      )}
      {item.status === 'done' && item.result && previewOpen && <ResultPreview item={item} />}
    </li>
  );
}

/** Every file in the queue, as rows on rules. */
export function QueueList({ queue, features }: { queue: FileQueue; features: RowFeatures }) {
  const unwritable = useUnwritable();
  // A short queue shows each finished file at once; a long one keeps the list short until a preview is asked for.
  const openPreviews = queue.items.length <= 3;
  return (
    <ul className="flex flex-col">
      {queue.items.map((item) => (
        <QueueRow key={item.id} item={item} queue={queue} features={features} unwritable={unwritable} previewOpenAtFirst={openPreviews} />
      ))}
    </ul>
  );
}
