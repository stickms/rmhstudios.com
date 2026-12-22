import { useCallback, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { defaultTarget, TARGETS, type OutputKind } from '@/lib/toolbox/convert/formats';
import { sameFormatTarget } from '@/lib/toolbox/convert/size-target';
import { CropEditor } from './ui/CropEditor';
import { FileDrop } from './ui/FileDrop';
import { LoadNotice, QueueActions, QueueOptions, RefusedNotice } from './ui/QueueControls';
import { QueueList } from './ui/QueueList';
import { SettingsPanel } from './ui/SettingsPanel';
import { hdrChoice, useConvertSettings, useFileQueue, useQueuePrefs } from './use-file-queue';

/**
 * The cropper: one picture, GIF or video, the part of the frame to keep chosen with a box on it, saved in its own
 * format by default. Pictures are cut by the browser's canvas; GIFs and video by ffmpeg.wasm, every frame alike. The
 * format and a size limit sit on the same row, as in the clipper, and the finished file is previewed with ways to copy
 * or share it.
 */
export function CropTool() {
  const { t } = useTranslation('toolbox');
  const [settings, setSettings] = useConvertSettings();
  const [savedPrefs, setPrefs] = useQueuePrefs();
  // The crop is chosen after the file is added, so nothing starts on its own here.
  const prefs = useMemo(() => ({ ...savedPrefs, autoStart: false }), [savedPrefs]);

  const queue = useFileQueue({
    settings,
    prefs,
    single: true,
    initialTarget: useCallback((kind, file) => sameFormatTarget(kind, file.name) ?? defaultTarget(kind, file.name), []),
    accepts: useCallback((kind) => kind === 'image' || kind === 'animation' || kind === 'video', []),
    notification: () => ({
      title: t('fx-notify-title', { defaultValue: 'Your crop is ready' }),
      body: t('fx-notify-body', { defaultValue: 'The cropped file has been saved.' }),
    }),
    workingTitle: (percent) => t('fx-title-working', { defaultValue: '{{percent}}% cropping', percent }),
  });

  const item = queue.items[0];
  const outputs = useMemo(() => new Set<OutputKind>(item ? [TARGETS[item.target].output] : []), [item]);

  return (
    <ToolFrame slug="crop">
      <FileDrop
        multiple={false}
        accept="image/*,video/*,.mkv,.avi,.heic,.heif"
        label={t('fx-drop-label', { defaultValue: 'Choose a picture, GIF or video' })}
        hint={t('fx-drop-hint', { defaultValue: 'The file stays on this device. A new file replaces the one here.' })}
        buttonLabel={t('fx-choose', { defaultValue: 'Choose a file' })}
        addLabel={t('fx-replace', { defaultValue: 'Choose another file' })}
        compact={Boolean(item)}
        onFiles={queue.add}
      />
      <RefusedNotice names={queue.refused} message={t('fx-refused', { defaultValue: 'The cropper takes pictures, GIFs and video.' })} />

      {item && (
        <ToolSection title={t('fx-part', { defaultValue: 'The part to keep' })}>
          {item.status === 'running' ? (
            <p className="t-body text-site-text-muted">{t('fx-locked', { defaultValue: 'The crop is being made. Stop it to change the box.' })}</p>
          ) : (
            <CropEditor key={item.id} file={item.file} kind={item.kind} value={item.crop} onChange={(crop) => queue.update(item.id, { crop })} />
          )}
        </ToolSection>
      )}

      {item && (
        <ToolSection title={t('fx-output', { defaultValue: 'Save' })}>
          <LoadNotice queue={queue} />
          <QueueList queue={queue} features={{ target: true, clip: false, size: true }} />
          <QueueActions queue={queue} againLabel={t('fx-start-again', { defaultValue: 'Crop it again' })} startLabel={t('fx-start', { defaultValue: 'Crop' })} />
        </ToolSection>
      )}

      {item && <SettingsPanel settings={settings} onChange={setSettings} outputs={outputs} hdr={hdrChoice([item], settings)} sizeLimited={item.maxBytes != null} />}

      <ToolSection title={t('fc-when-done', { defaultValue: 'When it is done' })}>
        <QueueOptions prefs={savedPrefs} onChange={setPrefs} hideAutoStart />
      </ToolSection>
    </ToolFrame>
  );
}
