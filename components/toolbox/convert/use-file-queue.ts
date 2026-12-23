import { useCallback, useEffect, useRef, useState } from 'react';
import { readJson, writeJson } from '@/lib/core/persist';
import { reportClientError } from '@/lib/client-errors';
import { requestScreenWakeLock } from '@/lib/shared/platform';
import type { Crop } from '@/lib/toolbox/convert/crop';
import { TARGETS, detectKind, extensionOf, type InputKind, type TargetId } from '@/lib/toolbox/convert/formats';
import { DEFAULT_SETTINGS, parseConvertSettings, type ConvertSettings } from '@/lib/toolbox/convert/settings';
import { chimeDone, chimeFailed } from './chime';
import type { LoadProgress } from './ffmpeg-engine';
import { redrawsPicture } from '@/lib/toolbox/convert/ffmpeg-args';
import { detectHdr, type HdrCheck } from '@/lib/toolbox/convert/hdr-detect';
import { JobError, runCombine, runJob, runSoundtrack, type JobFailure, type JobStage, type Soundtrack } from './run-job';

/**
 * The queue behind the converter, the compressor and the clipper: files in, one job at a time (ffmpeg.wasm runs one),
 * results out as object URLs. Also the comforts around it, each the visitor's to switch (`QueuePrefs`): start on
 * drop, download each file when it is done, a soft sound and a system notification when the queue is done, the
 * progress in the tab's title, the screen kept awake, and a warning before leaving with work running.
 */

export type ItemStatus = 'ready' | 'waiting' | 'running' | 'done' | 'failed' | 'cancelled';

export interface QueueItem {
  id: string;
  file: File;
  kind: InputKind;
  target: TargetId;
  trim: { start: number | null; end: number | null };
  fastCut: boolean;
  /** The part of the frame to keep, as fractions; null keeps the whole frame. */
  crop: Crop | null;
  maxBytes: number | null;
  /** Whether a video is HDR, once its header has been read. */
  hdr?: HdrCheck;
  /** Pictures combined into one animation: this item's job is their combination. */
  sources?: File[];
  /** With `sources`: the part of a sound the pictures are shown over, making a video. */
  soundtrack?: Soundtrack;
  /** This item's own settings, in place of the queue's. */
  settings?: ConvertSettings;
  /** This item's own answer to the queue's `neverLarger`. */
  neverLarger?: boolean;
  status: ItemStatus;
  stage?: JobStage;
  attempt?: number;
  /** 0 to 1 while running, when known. */
  progress: number | null;
  startedAt?: number;
  result?: QueueResult;
  error?: JobFailure;
  errorDetail?: string;
}

/** A finished file: an object URL for the preview and the download, with its name, size and type. */
export interface QueueResult {
  url: string;
  name: string;
  size: number;
  /** The MIME type of the result, for copying it to the clipboard or sharing it. */
  type: string;
  overSize?: boolean;
  kept?: boolean;
}

export interface QueuePrefs {
  autoStart: boolean;
  autoDownload: boolean;
  sound: boolean;
  notify: boolean;
}

const PREFS_KEY = 'rmh-filetools-prefs';
const SETTINGS_KEY = 'rmh-filetools-settings';
const TARGETS_KEY = 'rmh-filetools-targets';
const DEFAULT_PREFS: QueuePrefs = { autoStart: false, autoDownload: false, sound: true, notify: false };

function readPrefs(): QueuePrefs {
  const raw = readJson<Record<string, unknown>>(PREFS_KEY, {});
  const bool = (key: keyof QueuePrefs) => (typeof raw[key] === 'boolean' ? (raw[key] as boolean) : DEFAULT_PREFS[key]);
  return { autoStart: bool('autoStart'), autoDownload: bool('autoDownload'), sound: bool('sound'), notify: bool('notify') };
}

/** The visitor's comfort settings, shared by the three tools and kept on the device. */
export function useQueuePrefs(): [QueuePrefs, (patch: Partial<QueuePrefs>) => void] {
  const [prefs, setPrefs] = useState<QueuePrefs>(DEFAULT_PREFS);
  useEffect(() => setPrefs(readPrefs()), []);
  const update = useCallback((patch: Partial<QueuePrefs>) => {
    setPrefs((prev) => {
      const next = { ...prev, ...patch };
      writeJson(PREFS_KEY, next);
      return next;
    });
  }, []);
  return [prefs, update];
}

/** The conversion settings, shared by the three tools and kept on the device. */
export function useConvertSettings(): [ConvertSettings, (next: ConvertSettings) => void] {
  const [settings, setSettings] = useState<ConvertSettings>(DEFAULT_SETTINGS);
  useEffect(() => setSettings(parseConvertSettings(readJson<unknown>(SETTINGS_KEY, {}))), []);
  const update = useCallback((next: ConvertSettings) => {
    writeJson(SETTINGS_KEY, next);
    setSettings(next);
  }, []);
  return [settings, update];
}

/** The format last chosen for each kind of file, so the next file of that kind starts on it. */
export function rememberedTarget(kind: InputKind): TargetId | null {
  const all = readJson<Record<string, unknown>>(TARGETS_KEY, {});
  return typeof all[kind] === 'string' ? (all[kind] as TargetId) : null;
}

export function rememberTarget(kind: InputKind, target: TargetId): void {
  writeJson(TARGETS_KEY, { ...readJson<Record<string, unknown>>(TARGETS_KEY, {}), [kind]: target });
}

/** What to offer about HDR for the files in a queue. */
export interface HdrChoice {
  /** A file is HDR; otherwise one does not say, and is looked at as it converts. */
  certain: boolean;
  /** A file's picture is drawn again, so its HDR can be removed. */
  removable: boolean;
  /** An HDR file has its streams copied, so it stays HDR. */
  copied: boolean;
}

type HdrItem = Pick<QueueItem, 'target' | 'hdr' | 'fastCut'>;

/** The HDR choice for these files, or null when none of them is, or could be, HDR. */
export function hdrChoice(items: readonly HdrItem[], settings: ConvertSettings): HdrChoice | null {
  const withPicture = items.filter((i) => TARGETS[i.target].output !== 'audio');
  const hdr = withPicture.filter((i) => typeof i.hdr === 'object');
  const redrawn = (i: HdrItem) => redrawsPicture(i.target, settings, i.fastCut);
  const maybe = withPicture.some((i) => i.hdr === 'unknown' && redrawn(i));
  if (hdr.length === 0 && !maybe) return null;
  return { certain: hdr.length > 0, removable: maybe || hdr.some(redrawn), copied: hdr.some((i) => !redrawn(i)) };
}

/** Save a result through a download link. */
export function downloadResult(result: { url: string; name: string }): void {
  const a = document.createElement('a');
  a.href = result.url;
  a.download = result.name;
  a.rel = 'noopener';
  document.body.append(a);
  a.click();
  a.remove();
}

let nextId = 1;

/** One file and everything about its conversion, for {@link useFileQueue}'s `run`. */
export type RunSpec = Pick<QueueItem, 'file' | 'kind' | 'target' | 'trim' | 'fastCut' | 'crop' | 'maxBytes' | 'settings' | 'neverLarger'>;

export interface FileQueueOptions {
  settings: ConvertSettings;
  prefs: QueuePrefs;
  /** The format a newly added file starts on. */
  initialTarget: (kind: InputKind, file: File) => TargetId;
  /** The kinds this tool takes; others are listed as refused. */
  accepts: (kind: InputKind) => boolean;
  /** A size limit every newly added file starts with. */
  initialMaxBytes?: number | null;
  /** Keep one file: a new one replaces it (the clipper). */
  single?: boolean;
  /** Hand back the original when re-encoding does not make it smaller (the compressor). */
  neverLarger?: boolean;
  /** Text for the system notification, already translated. */
  notification: (done: number, failed: number) => { title: string; body: string };
  /** The tab title while working, already translated, given the percentage. */
  workingTitle: (percent: number) => string;
}

export function useFileQueue(options: FileQueueOptions) {
  const [items, setItems] = useState<QueueItem[]>([]);
  const [load, setLoad] = useState<LoadProgress | null>(null);
  const [refused, setRefused] = useState<string[]>([]);
  const itemsRef = useRef(items);
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const running = useRef(false);
  const batch = useRef({ done: 0, failed: 0 });
  /** Whoever is waiting for an item that `run` added. */
  const waiting = useRef(new Map<string, (result: QueueResult | null) => void>());
  const settle = useCallback((id: string, result: QueueResult | null) => {
    waiting.current.get(id)?.(result);
    waiting.current.delete(id);
  }, []);

  const commit = useCallback((next: QueueItem[]) => {
    itemsRef.current = next;
    setItems(next);
  }, []);
  const patch = useCallback(
    (id: string, change: Partial<QueueItem>) => {
      commit(itemsRef.current.map((item) => (item.id === id ? { ...item, ...change } : item)));
    },
    [commit],
  );

  const finishBatch = useCallback(() => {
    const { done, failed } = batch.current;
    batch.current = { done: 0, failed: 0 };
    if (done + failed === 0) return;
    const { prefs, notification } = optionsRef.current;
    if (prefs.sound) (failed > 0 ? chimeFailed : chimeDone)();
    if (prefs.notify && document.hidden && typeof Notification !== 'undefined' && Notification.permission === 'granted') {
      const { title, body } = notification(done, failed);
      try {
        new Notification(title, { body, tag: 'rmh-filetools' });
      } catch {
        /* some browsers only notify from a service worker */
      }
    }
  }, []);

  const pump = useCallback(async () => {
    if (running.current) return;
    running.current = true;
    const originalTitle = document.title;
    const release = requestScreenWakeLock();
    try {
      for (;;) {
        const item = itemsRef.current.find((i) => i.status === 'waiting');
        if (!item) break;
        patch(item.id, { status: 'running', progress: null, startedAt: Date.now(), stage: undefined, attempt: undefined });
        const { prefs, workingTitle } = optionsRef.current;
        const settings = item.settings ?? optionsRef.current.settings;
        const hooks = {
          onStage: (stage: JobStage, attempt?: number) => patch(item.id, { stage, attempt, progress: null }),
          onProgress: (fraction: number) => {
            patch(item.id, { progress: fraction });
            document.title = workingTitle(Math.round(fraction * 100));
          },
          onLoadProgress: (p: LoadProgress) => setLoad(p.loaded >= p.total && p.total > 0 ? null : p),
        };
        try {
          const result = item.soundtrack
            ? await runSoundtrack(item.sources ?? [item.file], item.soundtrack, item.target, settings, item.maxBytes, hooks)
            : item.sources
              ? await runCombine(item.sources, item.target, settings, hooks)
              : await runJob({ ...item, neverLarger: item.neverLarger ?? optionsRef.current.neverLarger }, settings, hooks);
          setLoad(null);
          const url = URL.createObjectURL(result.blob);
          const done: QueueResult = { url, name: result.name, size: result.blob.size, type: result.blob.type, overSize: result.overSize, kept: result.kept };
          // The visitor may have removed the item while it ran.
          if (!itemsRef.current.some((i) => i.id === item.id)) {
            URL.revokeObjectURL(url);
            settle(item.id, null);
            continue;
          }
          patch(item.id, { status: 'done', progress: 1, result: done });
          settle(item.id, done);
          batch.current.done++;
          if (prefs.autoDownload) downloadResult(done);
        } catch (err) {
          setLoad(null);
          const reason = err instanceof JobError ? err.reason : 'unknown';
          if (reason === 'cancelled') {
            patch(item.id, { status: 'cancelled', progress: null });
          } else {
            patch(item.id, { status: 'failed', progress: null, error: reason, errorDetail: err instanceof JobError ? err.detail : String(err) });
            batch.current.failed++;
            // A failure with no known cause is a bug to fix. The report names the formats and nothing else: never the
            // file's name, contents or the converter's log, because the tool promises that files stay on the device.
            if (reason === 'unknown') {
              reportClientError(new Error(`File tool failed: ${item.soundtrack ? 'soundtrack' : item.sources ? 'combine' : item.kind} .${extensionOf(item.file.name).slice(0, 8)} to ${item.target}`), {
                source: 'toolbox:file-tools',
              });
            } else if (reason === 'start-failed') {
              // The browser's own words about the converter, which has not been given the file yet.
              reportClientError(new Error(`Converter did not start: ${err instanceof JobError ? err.detail : ''}`), { source: 'toolbox:file-tools' });
            }
          }
          settle(item.id, null);
        }
      }
    } finally {
      running.current = false;
      document.title = originalTitle;
      release();
      finishBatch();
    }
  }, [patch, finishBatch, settle]);

  /** Convert one file now, or after what is running. `done` gives its result, or null when it failed or was stopped. */
  const run = useCallback(
    (spec: RunSpec): { id: string; done: Promise<QueueResult | null> } => {
      const id = `f${nextId++}`;
      const done = new Promise<QueueResult | null>((resolve) => waiting.current.set(id, resolve));
      commit([...itemsRef.current, { ...spec, id, status: 'waiting', progress: null }]);
      void pump();
      return { id, done };
    },
    [commit, pump],
  );

  const add = useCallback(
    (files: Iterable<File>) => {
      const { accepts, initialTarget, initialMaxBytes, prefs, single } = optionsRef.current;
      const added: QueueItem[] = [];
      const no: string[] = [];
      for (const file of files) {
        const kind = detectKind(file.name, file.type);
        if (!kind || !accepts(kind)) {
          no.push(file.name);
          continue;
        }
        added.push({
          id: `f${nextId++}`,
          file,
          kind,
          target: initialTarget(kind, file),
          trim: { start: null, end: null },
          fastCut: false,
          crop: null,
          maxBytes: initialMaxBytes ?? null,
          status: prefs.autoStart ? 'waiting' : 'ready',
          progress: null,
        });
        if (single) break;
      }
      setRefused(no);
      if (added.length === 0) return;
      if (single) {
        for (const old of itemsRef.current) if (old.result) URL.revokeObjectURL(old.result.url);
        commit(added);
      } else commit([...itemsRef.current, ...added]);
      for (const { id, file, kind } of added) if (kind === 'video') void detectHdr(file).then((hdr) => patch(id, { hdr }));
      if (prefs.autoStart) void pump();
    },
    [commit, patch, pump],
  );

  const update = useCallback(
    (id: string, change: Partial<Pick<QueueItem, 'target' | 'trim' | 'fastCut' | 'crop' | 'maxBytes'>>) => {
      const item = itemsRef.current.find((i) => i.id === id);
      if (!item || item.status === 'running') return;
      // A changed setting makes a finished file ready to run again.
      if (item.result) URL.revokeObjectURL(item.result.url);
      patch(id, { ...change, status: item.status === 'waiting' ? 'waiting' : 'ready', result: undefined, error: undefined, progress: null });
      if (change.target && !item.sources) rememberTarget(item.kind, change.target);
    },
    [patch],
  );

  const remove = useCallback(
    async (id: string) => {
      const item = itemsRef.current.find((i) => i.id === id);
      if (!item) return;
      if (item.status === 'running') (await import('./ffmpeg-engine')).cancelFfmpeg();
      if (item.result) URL.revokeObjectURL(item.result.url);
      commit(itemsRef.current.filter((i) => i.id !== id));
      settle(id, null);
    },
    [commit, settle],
  );

  /**
   * Queue every file that is ready, failed or cancelled, and start. With `again`, finished files run again too (their
   * old results are released), so a changed setting can be applied to a queue that is already done.
   */
  const start = useCallback(
    (ids?: string[], again = false) => {
      commit(
        itemsRef.current.map((item) => {
          if (ids && !ids.includes(item.id)) return item;
          if (item.status === 'ready' || item.status === 'failed' || item.status === 'cancelled') {
            return { ...item, status: 'waiting', error: undefined };
          }
          if (again && item.status === 'done') {
            if (item.result) URL.revokeObjectURL(item.result.url);
            return { ...item, status: 'waiting', result: undefined, progress: null };
          }
          return item;
        }),
      );
      void pump();
    },
    [commit, pump],
  );

  /** Stop the running file and everything waiting. */
  const cancel = useCallback(async () => {
    const held = itemsRef.current.filter((item) => item.status === 'waiting');
    commit(itemsRef.current.map((item) => (item.status === 'waiting' ? { ...item, status: 'ready' } : item)));
    for (const item of held) settle(item.id, null);
    (await import('./ffmpeg-engine')).cancelFfmpeg();
  }, [commit, settle]);

  const clear = useCallback(
    async (which: 'all' | 'done') => {
      if (which === 'all' && running.current) await cancel();
      const keep: QueueItem[] = [];
      for (const item of itemsRef.current) {
        const drop = which === 'all' || item.status === 'done';
        if (drop && item.result) URL.revokeObjectURL(item.result.url);
        if (!drop) keep.push(item);
      }
      commit(keep);
    },
    [cancel, commit],
  );

  /** Add one item that plays the listed pictures in order as an animation or video. */
  const combine = useCallback(
    (sourceIds: string[], target: TargetId) => {
      const sources = itemsRef.current.filter((i) => sourceIds.includes(i.id)).map((i) => i.file);
      if (sources.length < 2) return;
      commit([
        ...itemsRef.current,
        {
          id: `f${nextId++}`,
          file: sources[0]!,
          kind: 'image',
          target,
          trim: { start: null, end: null },
          fastCut: false,
          crop: null,
          maxBytes: null,
          sources,
          status: 'waiting',
          progress: null,
        },
      ]);
      void pump();
    },
    [commit, pump],
  );

  /** Add one item that shows pictures, in order, over part of a sound. */
  const addSoundtrack = useCallback(
    (sources: File[], soundtrack: Soundtrack, target: TargetId) => {
      if (sources.length === 0) return;
      const item: QueueItem = {
        id: `f${nextId++}`,
        file: sources[0]!,
        kind: 'image',
        target,
        trim: { start: null, end: null },
        fastCut: false,
        crop: null,
        maxBytes: null,
        sources,
        soundtrack,
        status: 'waiting',
        progress: null,
      };
      commit([...itemsRef.current, item]);
      void pump();
    },
    [commit, pump],
  );

  // Warn before leaving with work in progress; release every result when the tool closes.
  const busy = items.some((i) => i.status === 'running' || i.status === 'waiting');
  useEffect(() => {
    if (!busy) return;
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      event.preventDefault();
    };
    window.addEventListener('beforeunload', onBeforeUnload);
    return () => window.removeEventListener('beforeunload', onBeforeUnload);
  }, [busy]);
  useEffect(
    () => () => {
      for (const item of itemsRef.current) if (item.result) URL.revokeObjectURL(item.result.url);
      if (running.current) void import('./ffmpeg-engine').then((m) => m.cancelFfmpeg());
    },
    [],
  );

  return { items, add, run, update, remove, start, cancel, clear, combine, addSoundtrack, busy, load, refused };
}

export type FileQueue = ReturnType<typeof useFileQueue>;
