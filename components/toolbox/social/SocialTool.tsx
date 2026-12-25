import { useCallback, useEffect, useId, useMemo, useRef, useState, type DragEvent } from 'react';
import { ClipboardPaste, Download, Music, Search } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Notice } from '@/components/ui/rules';
import { Textarea } from '@/components/ui/textarea';
import { FieldError, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { buildArchive } from '@/lib/toolbox/convert/archive';
import { DownloadError } from '@/lib/toolbox/convert/download';
import { TARGETS, type OutputKind, type TargetId } from '@/lib/toolbox/convert/formats';
import { groupOf } from '@/lib/toolbox/social/item-options';
import { findSocialLinks, parseSocialLink } from '@/lib/toolbox/social/links';
import { instagramPageCode } from '@/lib/toolbox/social/post';
import { YouTubeError } from '@/lib/toolbox/social/youtube';
import { cn } from '@/lib/utils';
import type { Soundtrack } from '../convert/run-job';
import { LoadNotice, QueueActions } from '../convert/ui/QueueControls';
import { QueueList } from '../convert/ui/QueueList';
import { SettingsPanel } from '../convert/ui/SettingsPanel';
import { downloadResult, useConvertSettings, useFileQueue, useQueuePrefs, type FileQueue, type QueueItem } from '../convert/use-file-queue';
import { fetchMedia, forgetMedia, jobOf, pickedItems, signatureOf, soundChoices, type PickedItem } from './media-files';
import { MusicPanel } from './MusicPanel';
import { PostView, WorkStatus, type Work } from './PostView';
import { useSocialPosts } from './use-social-posts';
import { useYouTubeTab } from './youtube-connection';

function save(blob: Blob, name: string): void {
  const url = URL.createObjectURL(blob);
  downloadResult({ url, name });
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

/**
 * The media downloader: X, Instagram, TikTok and YouTube links in, however they are pasted, each post split into its pictures
 * and videos. Each item says how it is saved (its own format and size unless something is chosen), a carousel's items
 * share that or have their own, and what has to change is changed on this device by the file tools' own queue. Pictures
 * can also be put over part of a song as a video. This is the one file tool
 * that uses the server: it looks the post up and passes the files on, because the platforms let no other site read them.
 * YouTube turns the server away too, so its videos come through a YouTube tab in the visitor's own browser.
 */
export function SocialTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState('');
  const [note, setNote] = useState<{ kind: 'none' | 'clipboard' } | { kind: 'unsupported'; links: string[] } | null>(null);
  const [over, setOver] = useState(false);
  const [work, setWork] = useState<Work | null>(null);
  /** The latest conversion of each item, and what it was asked for. */
  const [made, setMade] = useState<ReadonlyMap<string, { job: string; signature: string }>>(new Map());
  const [failed, setFailed] = useState<'expired' | 'fetch' | 'tab' | null>(null);
  const [musicOpen, setMusicOpen] = useState(false);
  const [settings, setSettings] = useConvertSettings();
  const [prefs] = useQueuePrefs();
  const posts = useSocialPosts();
  const stop = useRef<AbortController | null>(null);
  const fieldId = useId();

  const queue = useFileQueue({
    settings,
    // Everything here is asked for with a button and saved by it, so nothing starts, saves or chimes on its own.
    prefs: { ...prefs, autoStart: false, autoDownload: false, sound: false },
    initialTarget: () => 'mp4',
    accepts: () => false,
    notification: (done, bad) => ({
      title: t('fc-notify-title', { defaultValue: 'Your files are ready' }),
      body:
        bad > 0
          ? t('fc-notify-body-failed', { defaultValue: '{{done}} converted, {{failed}} could not be.', done, failed: bad })
          : t('fc-notify-body', { defaultValue: '{{done}} converted.', done }),
    }),
    workingTitle: (percent) => t('fc-title-working', { defaultValue: '{{percent}}% converting', percent }),
  });

  const { add, addPage, retryUnlinked } = posts;
  const linked = useYouTubeTab((id) => {
    const link = parseSocialLink(`https://www.youtube.com/watch?v=${id}`);
    if (link) add([link]);
  });
  useEffect(() => {
    if (linked) retryUnlinked();
  }, [linked, retryUnlinked]);

  /** Take the posts named in `value`. False when it names none, so a paste of other text stays an ordinary paste. */
  const take = useCallback(
    (value: string): boolean => {
      const code = instagramPageCode(value);
      const opened = code && parseSocialLink(`https://www.instagram.com/p/${code}/`);
      if (opened) {
        setNote(null);
        void addPage(value, opened);
        return true;
      }
      const { links, unsupported } = findSocialLinks(value);
      if (links.length === 0 && unsupported.length === 0) return false;
      add(links);
      setNote(unsupported.length > 0 ? { kind: 'unsupported', links: unsupported } : null);
      return links.length > 0;
    },
    [add, addPage],
  );

  // A link pasted anywhere on the page is taken, as the other file tools take a pasted file.
  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest('input:not([type="file"]):not([type="checkbox"]), textarea, [contenteditable="true"]')) return;
      if (take(event.clipboardData?.getData('text/plain') ?? '')) event.preventDefault();
    };
    window.addEventListener('paste', onPaste);
    return () => window.removeEventListener('paste', onPaste);
  }, [take]);
  useEffect(
    () => () => {
      stop.current?.abort();
      forgetMedia();
    },
    [],
  );

  const submit = () => {
    if (take(text)) setText('');
    else if (findSocialLinks(text).unsupported.length === 0) setNote({ kind: 'none' });
  };
  const paste = async () => {
    try {
      const value = await navigator.clipboard.readText();
      if (!take(value) && findSocialLinks(value).unsupported.length === 0) setNote({ kind: 'none' });
    } catch {
      setNote({ kind: 'clipboard' });
    }
  };
  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    setOver(false);
    if (!take(event.dataTransfer.getData('text/uri-list') || event.dataTransfer.getData('text/plain'))) setNote({ kind: 'none' });
  };

  const { entries } = posts;
  const picked = useMemo(() => pickedItems(entries), [entries]);
  const pictures = picked.filter((p) => p.item.kind === 'photo');
  const sounds = useMemo(() => soundChoices(entries), [entries]);

  // Each item's conversion, while it is still what the item asks for.
  const jobs = useMemo(() => {
    const byId = new Map(queue.items.map((i) => [i.id, i]));
    const current = new Map<string, QueueItem>();
    for (const one of pickedItems(entries, true)) {
      const last = made.get(one.id);
      const job = last?.signature === signatureOf(one) ? byId.get(last.job) : undefined;
      if (job) current.set(one.id, job);
    }
    return current;
  }, [entries, made, queue.items]);

  // The videos made of pictures and music are files of their own, with the queue's list and buttons.
  const songs = queue.items.filter((i) => i.soundtrack);
  const songQueue: FileQueue = {
    ...queue,
    items: songs,
    busy: songs.some((i) => i.status === 'running' || i.status === 'waiting'),
    start: (ids, again) => queue.start(ids ?? songs.map((i) => i.id), again),
    clear: async (which) => {
      for (const i of songs) if (which === 'all' || i.status === 'done') await queue.remove(i.id);
    },
  };
  const outputs = new Set<OutputKind>(songs.map((i) => TARGETS[i.target].output));

  /**
   * Fetch the items one after another and, with `change`, make each what it was asked to be. Null when a file could not
   * be fetched or the visitor stopped it; an item that could not be converted says so itself and is left out.
   */
  const collect = async (items: readonly PickedItem[], change: boolean): Promise<File[] | null> => {
    const controller = new AbortController();
    const { signal } = controller;
    stop.current = controller;
    setFailed(null);
    const files: File[] = [];
    try {
      for (const [done, one] of items.entries()) {
        const at = (fraction: number | null) => setWork({ key: one.entry, done, total: items.length, fraction });
        at(0);
        const file = await fetchMedia(one.url, one.stem, { signal, onProgress: (p) => p.total > 0 && at(p.loaded / p.total), onJoin: () => at(null) });
        const job = change ? jobOf(one, file) : null;
        if (!job) {
          files.push(file);
          continue;
        }
        at(null);
        const before = jobs.get(one.id);
        let result = before?.status === 'done' ? before.result : null;
        if (!result) {
          const old = made.get(one.id);
          if (old) await queue.remove(old.job);
          const run = queue.run({ ...job, file, kind: groupOf(one.item), settings: one.options.settings ?? settings });
          setMade((prev) => new Map(prev).set(one.id, { job: run.id, signature: signatureOf(one) }));
          result = await run.done;
        }
        if (signal.aborted) return null;
        if (result) files.push(new File([await (await fetch(result.url)).blob()], result.name, { type: result.type }));
      }
      return files;
    } catch (err) {
      if (!signal.aborted) setFailed(err instanceof YouTubeError ? 'tab' : err instanceof DownloadError && err.reason === 'missing' ? 'expired' : 'fetch');
      return null;
    } finally {
      setWork(null);
    }
  };
  const halt = () => {
    stop.current?.abort();
    void queue.cancel();
  };

  const saveItems = async (items: readonly PickedItem[], apart = false) => {
    const files = await collect(items, true);
    if (!files || files.length === 0) return;
    if (files.length === 1) return save(files[0]!, files[0]!.name);
    if (apart) {
      for (const file of files) {
        save(file, file.name);
        // Browsers drop downloads that start on top of one another.
        await new Promise((resolve) => setTimeout(resolve, 400));
      }
      return;
    }
    const inputs = await Promise.all(files.map(async (f) => ({ name: f.name, data: new Uint8Array(await f.arrayBuffer()) })));
    const first = items[0]!.post;
    const name = items.every((i) => i.post.id === first.id) ? `${first.author || first.platform}-${first.id}.zip` : 'posts.zip';
    // Media is compressed already, so the ZIP only stores it.
    const [zip] = buildArchive(inputs, 'zip', 0, name);
    save(new Blob([zip!.data as BlobPart], { type: 'application/zip' }), zip!.name);
  };
  const makeVideo = async (sound: Soundtrack, target: TargetId) => {
    const files = await collect(pictures, false);
    if (files) queue.addSoundtrack(files, sound, target);
  };

  const busy = work !== null;
  const open = entries.filter((e) => e.post);
  return (
    <ToolFrame slug="downloader">
      <div
        className={cn('flex flex-col gap-3 rounded-site', over && 'outline-2 outline-offset-4 outline-site-text')}
        onDragOver={(e) => {
          e.preventDefault();
          setOver(true);
        }}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(false);
        }}
        onDrop={onDrop}
      >
        <Label htmlFor={fieldId}>{t('sd-links', { defaultValue: 'Links to posts' })}</Label>
        <Textarea
          id={fieldId}
          value={text}
          dir="ltr"
          rows={3}
          spellCheck={false}
          autoCapitalize="off"
          placeholder="https://www.instagram.com/p/…"
          aria-describedby={`${fieldId}-hint`}
          onChange={(e) => {
            setText(e.target.value);
            setNote(null);
          }}
          onPaste={(e) => {
            // The links go straight to the list; pasting anything else fills the field as usual.
            if (take(e.clipboardData.getData('text/plain'))) e.preventDefault();
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              submit();
            }
          }}
        />
        <p id={`${fieldId}-hint`} className="t-meta">
          {t('sd-links-hint-youtube', { defaultValue: 'X, Instagram, TikTok and YouTube. Paste one link, many, or a whole message with links in it.' })}
        </p>
        <div className="flex flex-wrap gap-3">
          <Button variant="primary" onClick={submit} disabled={text.trim() === ''}>
            <Search aria-hidden />
            {t('sd-get', { defaultValue: 'Get media' })}
          </Button>
          <Button onClick={() => void paste()}>
            <ClipboardPaste aria-hidden />
            {t('sd-paste', { defaultValue: 'Paste' })}
          </Button>
        </div>
        {note?.kind === 'none' && <FieldError>{t('sd-no-links-youtube', { defaultValue: 'No link to an X, Instagram, TikTok or YouTube post was found.' })}</FieldError>}
        {note?.kind === 'clipboard' && (
          <FieldError>{t('sd-no-clipboard', { defaultValue: 'The browser did not share the clipboard. Paste into the field instead.' })}</FieldError>
        )}
        {note?.kind === 'unsupported' && (
          <Notice tone="danger">
            <p className="t-body">{t('sd-unsupported', { defaultValue: 'These links are not to a single post. Open the post and copy its own link.' })}</p>
            <p dir="ltr" className="t-meta break-all">
              {note.links.join(', ')}
            </p>
          </Notice>
        )}
      </div>

      {entries.length > 0 && (
        <ToolSection
          title={t('sd-posts', { defaultValue: 'Posts' })}
          action={
            entries.length > 1 ? (
              <Button variant="ghost" size="sm" onClick={posts.clear}>
                {t('sd-clear-posts', { defaultValue: 'Clear posts' })}
              </Button>
            ) : undefined
          }
        >
          <ul className="flex flex-col">
            {entries.map((entry) => (
              <PostView
                key={entry.key}
                entry={entry}
                posts={posts}
                base={settings}
                jobs={jobs}
                work={work}
                lead={open.length === 1}
                onSave={(items, apart) => void saveItems(items, apart)}
                onStop={halt}
              />
            ))}
          </ul>
          <LoadNotice queue={queue} />
          {(open.length > 1 || pictures.length > 0 || musicOpen) && (
            <div className="flex flex-wrap items-center gap-3">
              {open.length > 1 && (
                <Button variant="primary" disabled={busy || picked.length === 0} onClick={() => void saveItems(picked)}>
                  <Download aria-hidden />
                  {t('sd-save-posts', { defaultValue: 'Download every post ({{n}})', n: picked.length })}
                </Button>
              )}
              {(pictures.length > 0 || musicOpen) && (
                <Button aria-expanded={musicOpen} onClick={() => setMusicOpen((o) => !o)}>
                  <Music aria-hidden />
                  {musicOpen ? t('sd-music-close', { defaultValue: 'Close music' }) : t('sd-music-open', { defaultValue: 'Add music' })}
                </Button>
              )}
              {open.length > 1 && work && <WorkStatus work={work} onStop={halt} />}
            </div>
          )}
          {failed && (
            <FieldError>
              {failed === 'tab'
                ? t('sd-yt-lost', { defaultValue: 'The YouTube tab was closed or reloaded. Open the video on YouTube and press the bookmark again.' })
                : failed === 'expired'
                ? t('sd-expired', { defaultValue: 'These posts were opened over an hour ago. Remove them and paste the links again.' })
                : t('sd-fetch-failed', { defaultValue: 'A file could not be fetched. Try again, or pick another size.' })}
            </FieldError>
          )}
        </ToolSection>
      )}

      {musicOpen && pictures.length > 0 && <MusicPanel pictures={pictures} sounds={sounds} busy={busy} onMake={(sound, target) => void makeVideo(sound, target)} />}

      {songs.length > 0 && (
        <>
          <ToolSection title={t('fc-files', { defaultValue: 'Files' })}>
            <QueueList queue={songQueue} features={{ target: true, clip: false, size: true }} />
            <QueueActions queue={songQueue} againLabel={t('fc-start-again', { defaultValue: 'Convert again' })} startLabel={t('fc-start-convert', { defaultValue: 'Convert' })} />
          </ToolSection>
          <SettingsPanel settings={settings} onChange={setSettings} outputs={outputs} sizeLimited={songs.every((i) => i.maxBytes != null)} />
        </>
      )}

      <p className="t-meta">
        {t('sd-privacy-youtube', {
          defaultValue:
            'This server opens the post and passes its files to you, and keeps none of them. X posts are looked up through FxTwitter. YouTube videos go straight from YouTube to your browser. Converting happens in this browser.',
        })}
      </p>
      <p className="t-meta">
        {t('sd-rights', { defaultValue: 'Public posts only. The pictures, video and music belong to the people who made them, so ask before you post them again.' })}
      </p>
    </ToolFrame>
  );
}
