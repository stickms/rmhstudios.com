import { useCallback, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { defaultTarget, TARGETS, type OutputKind } from '@/lib/toolbox/convert/formats';
import { sameFormatTarget } from '@/lib/toolbox/convert/size-target';
import { ClipEditor } from './ui/ClipEditor';
import { FileDrop } from './ui/FileDrop';
import { LoadNotice, QueueActions, QueueOptions, RefusedNotice } from './ui/QueueControls';
import { QueueList } from './ui/QueueList';
import { SettingsPanel } from './ui/SettingsPanel';
import { hdrChoice, useConvertSettings, useFileQueue, useQueuePrefs } from './use-file-queue';

/**
 * The clipper: one video, sound or GIF, the part to keep chosen on the player, saved in its own format by default.
 * The format and a size limit are on the same row, so a clip can leave as a smaller GIF or an MP4 in one pass.
 */
export function ClipTool() {
  const { t } = useTranslation('toolbox');
  const [settings, setSettings] = useConvertSettings();
  const [savedPrefs, setPrefs] = useQueuePrefs();
  // The clip is chosen after the file is added, so nothing starts on its own here.
  const prefs = useMemo(() => ({ ...savedPrefs, autoStart: false }), [savedPrefs]);

  const queue = useFileQueue({
    settings,
    prefs,
    single: true,
    initialTarget: useCallback((kind, file) => sameFormatTarget(kind, file.name) ?? defaultTarget(kind, file.name), []),
    accepts: useCallback((kind) => kind === 'video' || kind === 'audio' || kind === 'animation', []),
    notification: () => ({
      title: t('fk-notify-title', { defaultValue: 'Your clip is ready' }),
      body: t('fk-notify-body', { defaultValue: 'The clip has been saved.' }),
    }),
    workingTitle: (percent) => t('fk-title-working', { defaultValue: '{{percent}}% clipping', percent }),
  });

  const item = queue.items[0];
  const outputs = useMemo(() => new Set<OutputKind>(item ? [TARGETS[item.target].output] : []), [item]);

  return (
    <ToolFrame slug="clip">
      <FileDrop
        multiple={false}
        accept="video/*,audio/*,image/gif,.mkv,.avi,.flac,.opus"
        label={t('fk-drop-label', { defaultValue: 'Choose a video, sound or GIF' })}
        hint={t('fk-drop-hint', { defaultValue: 'The file stays on this device. A new file replaces the one here.' })}
        buttonLabel={t('fk-choose', { defaultValue: 'Choose a file' })}
        addLabel={t('fk-replace', { defaultValue: 'Choose another file' })}
        compact={Boolean(item)}
        onFiles={queue.add}
      />
      <RefusedNotice
        names={queue.refused}
        message={t('fk-refused', { defaultValue: 'The clipper takes video, sound and GIFs.' })}
      />

      {item && (
        <ToolSection title={t('fk-part', { defaultValue: 'The part to keep' })}>
          {item.status === 'running' ? (
            <p className="t-body text-site-text-muted">{t('fk-locked', { defaultValue: 'The clip is being made. Stop it to change the times.' })}</p>
          ) : (
            <ClipEditor
              key={item.id}
              file={item.file}
              kind={item.kind}
              value={{ trim: item.trim, fastCut: item.fastCut }}
              onChange={({ trim, fastCut }) => queue.update(item.id, { trim, fastCut })}
              allowFastCut={item.kind !== 'animation' && item.target === sameFormatTarget(item.kind, item.file.name)}
            />
          )}
        </ToolSection>
      )}

      {item && (
        <ToolSection title={t('fk-output', { defaultValue: 'Save' })}>
          <LoadNotice queue={queue} />
          <QueueList queue={queue} features={{ target: true, clip: false, size: true }} />
          <QueueActions queue={queue} againLabel={t('fk-start-again', { defaultValue: 'Make it again' })} startLabel={t('fk-start', { defaultValue: 'Make the clip' })} />
        </ToolSection>
      )}

      {item && !item.fastCut && (
        <SettingsPanel settings={settings} onChange={setSettings} outputs={outputs} hdr={hdrChoice([item], settings)} sizeLimited={item.maxBytes != null} />
      )}

      <ToolSection title={t('fc-when-done', { defaultValue: 'When it is done' })}>
        <QueueOptions prefs={savedPrefs} onChange={setPrefs} hideAutoStart />
      </ToolSection>
    </ToolFrame>
  );
}
