import { useState } from 'react';
import { Archive, Play, RotateCcw, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/rules';
import { ToolSwitch } from '@/components/toolbox/ToolFrame';
import { buildArchive } from '@/lib/toolbox/convert/archive';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { chimeDone } from '../chime';
import { downloadResult, type FileQueue, type QueuePrefs } from '../use-file-queue';

/** The comforts, each off or on for this device: start on drop, save on finish, a soft sound, a notification. */
export function QueueOptions({
  prefs,
  onChange,
  hideAutoStart = false,
}: {
  prefs: QueuePrefs;
  onChange: (patch: Partial<QueuePrefs>) => void;
  /** For a tool where something is chosen after the file is added (the clipper). */
  hideAutoStart?: boolean;
}) {
  const { t } = useTranslation('toolbox');
  const [blocked, setBlocked] = useState(false);

  const setNotify = async (on: boolean) => {
    setBlocked(false);
    if (!on) return onChange({ notify: false });
    if (typeof Notification === 'undefined') return setBlocked(true);
    const permission = Notification.permission === 'default' ? await Notification.requestPermission() : Notification.permission;
    if (permission === 'granted') onChange({ notify: true });
    else setBlocked(true);
  };

  return (
    <div className="flex flex-col">
      {!hideAutoStart && (
        <ToolSwitch
          label={t('fc-pref-auto-start', { defaultValue: 'Start as soon as files are added' })}
          checked={prefs.autoStart}
          onCheckedChange={(autoStart) => onChange({ autoStart })}
        />
      )}
      <ToolSwitch
        label={t('fc-pref-auto-download', { defaultValue: 'Download each file when it is done' })}
        checked={prefs.autoDownload}
        onCheckedChange={(autoDownload) => onChange({ autoDownload })}
      />
      <div className="flex flex-wrap items-center gap-x-4">
        <ToolSwitch
          label={t('fc-pref-sound', { defaultValue: 'Play a soft sound when everything is done' })}
          checked={prefs.sound}
          onCheckedChange={(sound) => onChange({ sound })}
        />
        <Button variant="ghost" size="sm" onClick={() => chimeDone()}>
          {t('fc-pref-sound-test', { defaultValue: 'Hear it' })}
        </Button>
      </div>
      <ToolSwitch
        label={t('fc-pref-notify', { defaultValue: 'Notify me when done while I am in another tab' })}
        checked={prefs.notify}
        onCheckedChange={(on) => void setNotify(on)}
      />
      {blocked && (
        <p className="t-meta" role="status">
          {t('fc-pref-notify-blocked', {
            defaultValue: 'This browser has notifications turned off for this site. Allow them in the site settings to use this.',
          })}
        </p>
      )}
    </div>
  );
}

/** The one-time download of the converter, with how far it has got. */
export function LoadNotice({ queue }: { queue: FileQueue }) {
  const { t } = useTranslation('toolbox');
  if (!queue.load) return null;
  const { loaded, total } = queue.load;
  return (
    <p className="t-meta" role="status">
      {total > 0
        ? t('fc-loading-engine', {
            defaultValue: 'Downloading the converter once ({{loaded}} of {{total}}). Later files start straight away.',
            loaded: formatBytes(loaded),
            total: formatBytes(total),
          })
        : t('fc-loading-engine-unknown', {
            defaultValue: 'Downloading the converter once ({{loaded}}). Later files start straight away.',
            loaded: formatBytes(loaded),
          })}
    </p>
  );
}

/** Start, stop, save everything as one ZIP, and clear. */
export function QueueActions({ queue, startLabel, againLabel }: { queue: FileQueue; startLabel: string; againLabel: string }) {
  const { t } = useTranslation('toolbox');
  const [zipping, setZipping] = useState(false);
  const startable = queue.items.some((i) => i.status === 'ready' || i.status === 'failed' || i.status === 'cancelled');
  const done = queue.items.filter((i) => i.status === 'done' && i.result);

  const downloadAll = async () => {
    setZipping(true);
    try {
      const files = await Promise.all(
        done.map(async (item) => ({
          name: item.result!.name,
          data: new Uint8Array(await (await fetch(item.result!.url)).arrayBuffer()),
        })),
      );
      // Media is compressed already, so the ZIP only stores it.
      const [zip] = buildArchive(files, 'zip', 0, 'converted.zip');
      const url = URL.createObjectURL(new Blob([zip!.data as BlobPart], { type: 'application/zip' }));
      downloadResult({ url, name: zip!.name });
      setTimeout(() => URL.revokeObjectURL(url), 60_000);
    } finally {
      setZipping(false);
    }
  };

  if (queue.items.length === 0) return null;
  return (
    <div className="flex flex-wrap items-center gap-3">
      {queue.busy ? (
        <Button variant="danger" onClick={() => void queue.cancel()}>
          <Square aria-hidden />
          {t('fc-stop', { defaultValue: 'Stop' })}
        </Button>
      ) : startable || done.length === 0 ? (
        <Button variant="primary" onClick={() => queue.start()} disabled={!startable}>
          <Play aria-hidden />
          {startLabel}
        </Button>
      ) : (
        // Everything is done: running it again applies settings changed since.
        <Button onClick={() => queue.start(undefined, true)}>
          <RotateCcw aria-hidden />
          {againLabel}
        </Button>
      )}
      {done.length > 1 && (
        <Button onClick={() => void downloadAll()} loading={zipping}>
          <Archive aria-hidden />
          {t('fc-download-all', { defaultValue: 'Download all as ZIP' })}
        </Button>
      )}
      {done.length > 0 && (
        <Button variant="ghost" onClick={() => void queue.clear('done')}>
          {t('fc-clear-done', { defaultValue: 'Clear finished' })}
        </Button>
      )}
      <Button variant="ghost" onClick={() => void queue.clear('all')}>
        {t('fc-clear-all', { defaultValue: 'Clear all' })}
      </Button>
    </div>
  );
}

/** Files that were not taken, named, so the visitor knows why nothing happened. */
export function RefusedNotice({ names, message }: { names: string[]; message: string }) {
  if (names.length === 0) return null;
  return (
    <Notice tone="danger">
      <p className="t-body">{message}</p>
      <p className="t-meta break-all">{names.join(', ')}</p>
    </Notice>
  );
}
