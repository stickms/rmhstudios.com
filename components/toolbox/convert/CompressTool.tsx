import { useCallback, useEffect, useId, useMemo, useState } from 'react';
import { Download, PackagePlus, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Slider } from '@/components/ui/slider';
import { Tabs } from '@/components/ui/tabs';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { LabeledInput, LabeledSelect } from '@/components/toolbox/fields';
import { ARCHIVE_FORMATS, buildArchive, type ArchiveFormat, type ArchiveLevel } from '@/lib/toolbox/convert/archive';
import { TARGETS, type OutputKind } from '@/lib/toolbox/convert/formats';
import { compressTarget, parseSize, SIZE_PRESETS_MB } from '@/lib/toolbox/convert/size-target';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { FileDrop } from './ui/FileDrop';
import { LoadNotice, QueueActions, QueueOptions, RefusedNotice } from './ui/QueueControls';
import { QueueList } from './ui/QueueList';
import { SettingsPanel } from './ui/SettingsPanel';
import { hdrChoice, downloadResult, useConvertSettings, useFileQueue, useQueuePrefs } from './use-file-queue';

type Mode = 'shrink' | 'archive';

/**
 * The file compressor, in two modes. "Make smaller" re-encodes video, sound, GIFs and pictures, under a chosen size
 * when one is given (the bitrate is worked out from the length, then tried again smaller if the file comes out over).
 * "Archive" packs any files into a ZIP, or compresses each with GZIP, zlib or raw Deflate, at a chosen level.
 */
export function CompressTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('shrink');
  return (
    <ToolFrame slug="compress">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('fz-mode', { defaultValue: 'How to compress' })}
        tabs={[
          { id: 'shrink', label: t('fz-tab-shrink', { defaultValue: 'Make media smaller' }) },
          { id: 'archive', label: t('fz-tab-archive', { defaultValue: 'Archive any files' }) },
        ]}
      />
      {mode === 'shrink' ? <ShrinkMode /> : <ArchiveMode />}
    </ToolFrame>
  );
}

const NO_LIMIT = 'none';
const CUSTOM = 'custom';

/** The size limit a choice means: bytes, `null` for none, `undefined` while a typed size is not one yet. */
function sizeOf(choice: string, custom: string): number | null | undefined {
  if (choice === NO_LIMIT) return null;
  if (choice === CUSTOM) return parseSize(custom) ?? undefined;
  return Number(choice) * 1e6;
}

function ShrinkMode() {
  const { t } = useTranslation('toolbox');
  const [settings, setSettings] = useConvertSettings();
  const [prefs, setPrefs] = useQueuePrefs();
  const [choice, setChoice] = useState('8');
  const [custom, setCustom] = useState('');
  const customBytes = parseSize(custom);
  const maxBytes = sizeOf(choice, custom) ?? null;

  const queue = useFileQueue({
    settings,
    prefs,
    initialTarget: useCallback((kind, file) => compressTarget(kind, file.name), []),
    accepts: useCallback((kind) => kind !== 'data', []),
    initialMaxBytes: maxBytes,
    neverLarger: true,
    notification: (done, failed) => ({
      title: t('fz-notify-title', { defaultValue: 'Your files are smaller' }),
      body:
        failed > 0
          ? t('fc-notify-body-failed', { defaultValue: '{{done}} converted, {{failed}} could not be.', done, failed })
          : t('fz-notify-body', { defaultValue: '{{done}} compressed.', done }),
    }),
    workingTitle: (percent) => t('fz-title-working', { defaultValue: '{{percent}}% compressing', percent }),
  });

  // A new size applies to every file that is not running; a finished file becomes ready to run again.
  const { items, update } = queue;
  const applySize = (nextChoice: string, nextCustom: string) => {
    setChoice(nextChoice);
    setCustom(nextCustom);
    const bytes = sizeOf(nextChoice, nextCustom);
    if (bytes === undefined) return;
    for (const item of items) if (item.status !== 'running' && item.maxBytes !== bytes) update(item.id, { maxBytes: bytes });
  };

  const outputs = useMemo(() => new Set<OutputKind>(items.map((i) => TARGETS[i.target].output)), [items]);

  return (
    <>
      <ToolSection title={t('fz-size', { defaultValue: 'Size' })}>
        <div className="grid gap-4 sm:grid-cols-2">
          <LabeledSelect
            label={t('fz-size-limit', { defaultValue: 'Each file under' })}
            value={choice}
            onChange={(next) => applySize(next, custom)}
            options={[
              ...SIZE_PRESETS_MB.map((mb) => ({ value: String(mb), label: t('fz-mb', { defaultValue: '{{mb}} MB', mb }) })),
              { value: CUSTOM, label: t('fz-size-custom', { defaultValue: 'Another size' }) },
              { value: NO_LIMIT, label: t('fz-size-none', { defaultValue: 'No limit, use the quality setting' }) },
            ]}
          />
          {choice === CUSTOM && (
            <div className="flex flex-col gap-2">
              <LabeledInput
                label={t('fz-size-custom-label', { defaultValue: 'Size' })}
                value={custom}
                onChange={(next) => applySize(CUSTOM, next)}
                placeholder="750 KB"
                invalid={custom.trim() !== '' && customBytes == null}
              />
              {custom.trim() !== '' && customBytes == null && (
                <FieldError>{t('fz-size-bad', { defaultValue: 'Write a size such as 750 KB, 3.5 MB or 1 GB.' })}</FieldError>
              )}
            </div>
          )}
        </div>
        <p className="t-meta">
          {t('fz-size-hint', {
            defaultValue:
              'Video and sound are aimed at the size from their length and tried again smaller if they come out over. Lossless formats (WAV, FLAC, PNG) only get smaller through their own settings.',
          })}
        </p>
      </ToolSection>

      <FileDrop
        label={t('fz-drop-label', { defaultValue: 'Choose files to make smaller' })}
        hint={t('fz-drop-hint', { defaultValue: 'Video, audio, GIFs and pictures. Files stay on this device.' })}
        buttonLabel={t('fc-choose', { defaultValue: 'Choose files' })}
        addLabel={t('fc-add-more', { defaultValue: 'Add more files' })}
        compact={items.length > 0}
        onFiles={queue.add}
      />
      <RefusedNotice
        names={queue.refused}
        message={t('fz-refused', {
          defaultValue: 'These files are not video, audio or pictures. Use Archive to compress any other file.',
        })}
      />

      {items.length > 0 && (
        <ToolSection title={t('fc-files', { defaultValue: 'Files' })}>
          <LoadNotice queue={queue} />
          <QueueList queue={queue} features={{ target: true, clip: true, size: true }} />
          <QueueActions queue={queue} againLabel={t('fz-start-again', { defaultValue: 'Compress again' })} startLabel={t('fz-start', { defaultValue: 'Compress' })} />
        </ToolSection>
      )}

      {items.length > 0 && (
        <SettingsPanel
          settings={settings}
          onChange={setSettings}
          outputs={outputs}
          hdr={hdrChoice(items, settings)}
          sizeLimited={items.every((i) => i.maxBytes != null)}
        />
      )}

      <ToolSection title={t('fc-when-done', { defaultValue: 'When it is done' })}>
        <QueueOptions prefs={prefs} onChange={setPrefs} />
      </ToolSection>
    </>
  );
}

interface Packed {
  name: string;
  url: string;
  size: number;
  /** The bytes that went in. */
  before: number;
}

function formatLabel(t: ReturnType<typeof useTranslation>['t'], format: ArchiveFormat): string {
  switch (format) {
    case 'zip':
      return t('fz-format-zip', { defaultValue: 'ZIP, every file in one archive' });
    case 'gzip':
      return t('fz-format-gzip', { defaultValue: 'GZIP (.gz), each file on its own' });
    case 'zlib':
      return t('fz-format-zlib', { defaultValue: 'zlib (.zz), each file on its own' });
    case 'deflate':
      return t('fz-format-deflate', { defaultValue: 'Raw Deflate, each file on its own' });
  }
}

function ArchiveMode() {
  const { t } = useTranslation('toolbox');
  const [files, setFiles] = useState<File[]>([]);
  const [format, setFormat] = useState<ArchiveFormat>('zip');
  const [level, setLevel] = useState<ArchiveLevel>(6);
  const [name, setName] = useState('archive');
  const [packed, setPacked] = useState<Packed[]>([]);
  const [working, setWorking] = useState(false);
  const [failed, setFailed] = useState(false);
  const levelId = useId();

  const clearPacked = useCallback(() => {
    setPacked((prev) => {
      for (const p of prev) URL.revokeObjectURL(p.url);
      return [];
    });
  }, []);
  useEffect(() => clearPacked, [clearPacked]);

  const pack = async () => {
    clearPacked();
    setFailed(false);
    setWorking(true);
    // Let the "working" state paint before the archive takes the main thread.
    await new Promise((resolve) => setTimeout(resolve, 30));
    try {
      const inputs = await Promise.all(
        files.map(async (f) => ({ name: f.name, data: new Uint8Array(await f.arrayBuffer()), mtime: f.lastModified })),
      );
      const zipName = `${name.trim().replace(/[\\/:*?"<>|]/g, '_') || 'archive'}.zip`;
      const out = buildArchive(inputs, format, level, zipName);
      const total = files.reduce((s, f) => s + f.size, 0);
      setPacked(
        out.map((o, i) => ({
          name: o.name,
          url: URL.createObjectURL(new Blob([o.data as BlobPart], { type: format === 'zip' ? 'application/zip' : 'application/octet-stream' })),
          size: o.data.length,
          before: format === 'zip' ? total : files[i]!.size,
        })),
      );
    } catch {
      setFailed(true);
    } finally {
      setWorking(false);
    }
  };

  return (
    <>
      <FileDrop
        label={t('fz-archive-drop', { defaultValue: 'Choose files to archive' })}
        hint={t('fz-archive-hint', { defaultValue: 'Any kind of file. They stay on this device.' })}
        buttonLabel={t('fc-choose', { defaultValue: 'Choose files' })}
        addLabel={t('fc-add-more', { defaultValue: 'Add more files' })}
        compact={files.length > 0}
        onFiles={(added) => {
          clearPacked();
          setFiles((prev) => [...prev, ...added]);
        }}
      />

      {files.length > 0 && (
        <ToolSection
          title={t('fc-files', { defaultValue: 'Files' })}
          action={
            <Button
              variant="ghost"
              onClick={() => {
                setFiles([]);
                clearPacked();
              }}
            >
              {t('fc-clear-all', { defaultValue: 'Clear all' })}
            </Button>
          }
        >
          <ul className="flex flex-col">
            {files.map((file, i) => (
              <ResultRow
                key={`${file.name}-${i}`}
                as="li"
                label={<span className="break-all">{file.name}</span>}
                value={formatBytes(file.size)}
                action={
                  <IconButton
                    icon={X}
                    variant="ghost"
                    label={t('fc-remove', { defaultValue: 'Remove {{name}}', name: file.name })}
                    onClick={() => {
                      clearPacked();
                      setFiles((prev) => prev.filter((_, j) => j !== i));
                    }}
                  />
                }
              />
            ))}
          </ul>
        </ToolSection>
      )}

      <ToolSection title={t('fz-archive-settings', { defaultValue: 'Archive' })}>
        <div className="grid gap-4 sm:grid-cols-2">
          <LabeledSelect
            label={t('fz-format', { defaultValue: 'Format' })}
            value={format}
            onChange={(f) => {
              clearPacked();
              setFormat(f);
            }}
            options={ARCHIVE_FORMATS.map((f) => ({ value: f, label: formatLabel(t, f) }))}
          />
          {format === 'zip' && (
            <LabeledInput label={t('fz-archive-name', { defaultValue: 'Archive name' })} value={name} onChange={setName} />
          )}
          <div className="flex flex-col gap-2">
            <span id={levelId} className="t-label">
              {t('fz-level', { defaultValue: 'Compression level {{level}}', level })}
            </span>
            <Slider
              value={[level]}
              min={0}
              max={9}
              step={1}
              aria-labelledby={levelId}
              onValueChange={([v]) => {
                clearPacked();
                setLevel((v ?? 6) as ArchiveLevel);
              }}
            />
            <p className="t-meta">
              {t('fz-level-hint', {
                defaultValue: '0 only stores the files, 9 is smallest and slowest. Video, music and photos are compressed already and barely shrink.',
              })}
            </p>
          </div>
        </div>
        <Button variant="primary" className="self-start" disabled={files.length === 0} loading={working} onClick={() => void pack()}>
          <PackagePlus aria-hidden />
          {t('fz-pack', { defaultValue: 'Make the archive' })}
        </Button>
        {failed && (
          <FieldError>
            {t('fz-pack-failed', { defaultValue: 'The archive could not be made. The files may be too large for the browser to hold at once.' })}
          </FieldError>
        )}
      </ToolSection>

      {packed.length > 0 && (
        <ToolSection title={t('fz-result', { defaultValue: 'Result' })}>
          <ul className="flex flex-col">
            {packed.map((p) => (
              <ResultRow
                key={p.url}
                as="li"
                mono={false}
                label={<span className="break-all">{p.name}</span>}
                value={
                  p.size < p.before
                    ? t('fz-before-after-saved', {
                        defaultValue: '{{before}} to {{after}}, {{percent}}% smaller',
                        before: formatBytes(p.before),
                        after: formatBytes(p.size),
                        percent: Math.round((1 - p.size / Math.max(1, p.before)) * 100),
                      })
                    : t('fz-before-after-larger', {
                        defaultValue: '{{before}} to {{after}}. These files were compressed already, so they did not get smaller.',
                        before: formatBytes(p.before),
                        after: formatBytes(p.size),
                      })
                }
                action={
                  <IconButton
                    icon={Download}
                    label={t('fz-download-name', { defaultValue: 'Download {{name}}', name: p.name })}
                    onClick={() => downloadResult(p)}
                  />
                }
              />
            ))}
          </ul>
        </ToolSection>
      )}
    </>
  );
}
