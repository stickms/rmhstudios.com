import { useCallback, useMemo, useState } from 'react';
import { Layers } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { LabeledSelect } from '@/components/toolbox/fields';
import { ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { COMBINE_TARGETS } from '@/lib/toolbox/convert/ffmpeg-args';
import { defaultTarget, LARGE_FILE_BYTES, TARGETS, type OutputKind, type TargetId } from '@/lib/toolbox/convert/formats';
import { FileDrop } from './ui/FileDrop';
import { LoadNotice, QueueActions, QueueOptions, RefusedNotice } from './ui/QueueControls';
import { QueueList } from './ui/QueueList';
import { SettingsPanel } from './ui/SettingsPanel';
import { hdrChoice, rememberedTarget, useConvertSettings, useFileQueue, useQueuePrefs } from './use-file-queue';

/**
 * The file converter: video, sound, GIFs, pictures and data files, each to the formats of its own kind, plus the
 * crossings that make sense (a video's sound, a video's frames, a GIF as a video, pictures as one animation). Each file
 * can also be clipped and fitted under a size here, so one pass does all three. Everything runs on the device:
 * ffmpeg.wasm for timed media, the browser's canvas for pictures, and plain parsers for data.
 */
export function ConvertTool() {
  const { t } = useTranslation('toolbox');
  const [settings, setSettings] = useConvertSettings();
  const [prefs, setPrefs] = useQueuePrefs();
  const [combineTarget, setCombineTarget] = useState<TargetId>('gif');

  const queue = useFileQueue({
    settings,
    prefs,
    initialTarget: useCallback((kind, file) => defaultTarget(kind, file.name, rememberedTarget(kind)), []),
    accepts: useCallback(() => true, []),
    notification: (done, failed) => ({
      title: t('fc-notify-title', { defaultValue: 'Your files are ready' }),
      body:
        failed > 0
          ? t('fc-notify-body-failed', { defaultValue: '{{done}} converted, {{failed}} could not be.', done, failed })
          : t('fc-notify-body', { defaultValue: '{{done}} converted.', done }),
    }),
    workingTitle: (percent) => t('fc-title-working', { defaultValue: '{{percent}}% converting', percent }),
  });

  const outputs = useMemo(() => new Set<OutputKind>(queue.items.map((i) => TARGETS[i.target].output)), [queue.items]);
  const pictures = queue.items.filter((i) => i.kind === 'image' && !i.sources);
  const large = queue.items.some((i) => i.file.size > LARGE_FILE_BYTES);

  return (
    <ToolFrame slug="convert">
      <FileDrop
        label={t('fc-drop-label', { defaultValue: 'Choose files to convert' })}
        hint={t('fc-drop-hint', {
          defaultValue: 'Video, audio, GIFs, pictures, and JSON, YAML, TOML or CSV. Files stay on this device.',
        })}
        buttonLabel={t('fc-choose', { defaultValue: 'Choose files' })}
        addLabel={t('fc-add-more', { defaultValue: 'Add more files' })}
        compact={queue.items.length > 0}
        onFiles={queue.add}
      />
      <RefusedNotice
        names={queue.refused}
        message={t('fc-refused', { defaultValue: 'These files are not a kind this tool can convert.' })}
      />
      {large && (
        <p className="t-meta" role="status">
          {t('fc-large', {
            defaultValue: 'Files over 1 GB may be more than the browser can hold in memory. Clip them shorter if one fails.',
          })}
        </p>
      )}

      {queue.items.length > 0 && (
        <ToolSection title={t('fc-files', { defaultValue: 'Files' })}>
          <LoadNotice queue={queue} />
          <QueueList queue={queue} features={{ target: true, clip: true, size: true, crop: true }} />
          <QueueActions queue={queue} againLabel={t('fc-start-again', { defaultValue: 'Convert again' })} startLabel={t('fc-start-convert', { defaultValue: 'Convert' })} />
        </ToolSection>
      )}

      {pictures.length > 1 && (
        <ToolSection title={t('fc-combine', { defaultValue: 'Pictures into one animation' })}>
          <p className="t-body text-site-text-muted">
            {t('fc-combine-hint', {
              defaultValue: 'Play the {{n}} pictures in the list, in order, as one GIF or video. Set how long each one shows under Animation settings.',
              n: pictures.length,
            })}
          </p>
          <div className="flex flex-wrap items-end gap-3">
            <div className="min-w-48">
              <LabeledSelect
                label={t('fc-combine-format', { defaultValue: 'Make a' })}
                value={combineTarget}
                onChange={(value) => setCombineTarget(value)}
                options={COMBINE_TARGETS.map((id) => ({ value: id, label: TARGETS[id].label }))}
              />
            </div>
            <Button
              onClick={() =>
                queue.combine(
                  pictures.map((i) => i.id),
                  combineTarget,
                )
              }
            >
              <Layers aria-hidden />
              {t('fc-combine-go', { defaultValue: 'Combine' })}
            </Button>
          </div>
        </ToolSection>
      )}

      {queue.items.length > 0 && (
        <SettingsPanel
          settings={settings}
          onChange={setSettings}
          outputs={pictures.length > 1 ? new Set([...outputs, 'animation']) : outputs}
          sizeLimited={queue.items.length > 0 && queue.items.every((i) => i.maxBytes != null)}
          hdr={hdrChoice(queue.items, settings)}
          singleFrame={queue.items.some((i) => i.target === 'frame')}
        />
      )}

      <ToolSection title={t('fc-when-done', { defaultValue: 'When it is done' })}>
        <QueueOptions prefs={prefs} onChange={setPrefs} />
      </ToolSection>

      <p className="t-meta">
        {t('fc-privacy', {
          defaultValue:
            'Converting happens in this browser with FFmpeg, so nothing is uploaded. Video and audio need a one-time download of about 10 MB.',
        })}
      </p>
    </ToolFrame>
  );
}
