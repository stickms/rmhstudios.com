import { useCallback, useEffect, useId, useMemo, useRef, useState, type DragEvent } from 'react';
import { ClipboardPaste, Download, FileCog, Music, Search, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Notice } from '@/components/ui/rules';
import { Textarea } from '@/components/ui/textarea';
import { FieldError, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { buildArchive } from '@/lib/toolbox/convert/archive';
import { DownloadError } from '@/lib/toolbox/convert/download';
import { TARGETS, type OutputKind, type TargetId } from '@/lib/toolbox/convert/formats';
import { compressTarget } from '@/lib/toolbox/convert/size-target';
import { findSocialLinks } from '@/lib/toolbox/social/links';
import { cn } from '@/lib/utils';
import type { Soundtrack } from '../convert/run-job';
import { LoadNotice, QueueActions, QueueOptions } from '../convert/ui/QueueControls';
import { QueueList } from '../convert/ui/QueueList';
import { SettingsPanel } from '../convert/ui/SettingsPanel';
import { downloadResult, hdrChoice, useConvertSettings, useFileQueue, useQueuePrefs } from '../convert/use-file-queue';
import { fetchMedia, forgetMedia, itemAt, pickedItems, soundChoices, type PickedItem } from './media-files';
import { MusicPanel } from './MusicPanel';
import { PostView } from './PostView';
import { useSocialPosts, type PostEntry } from './use-social-posts';

interface Fetching {
  done: number;
  total: number;
  /** Of the file being fetched, 0 to 1. */
  fraction: number;
}

function save(blob: Blob, name: string): void {
  const url = URL.createObjectURL(blob);
  downloadResult({ url, name });
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

/**
 * The media downloader: X, Instagram and TikTok links in, however they are pasted, each post split into its pictures
 * and videos. What is picked is saved as it is, or goes to the file tools' own queue to be converted, compressed,
 * clipped or cropped on this device; pictures can also be put over part of a song as a video. This is the one file tool
 * that uses the server: it looks the post up and passes the files on, because the platforms let no other site read them.
 */
export function SocialTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState('');
  const [note, setNote] = useState<{ kind: 'none' | 'clipboard' } | { kind: 'unsupported'; links: string[] } | null>(null);
  const [over, setOver] = useState(false);
  const [fetching, setFetching] = useState<Fetching | null>(null);
  const [failed, setFailed] = useState<'expired' | 'fetch' | null>(null);
  const [musicOpen, setMusicOpen] = useState(false);
  const [settings, setSettings] = useConvertSettings();
  const [prefs, setPrefs] = useQueuePrefs();
  const posts = useSocialPosts();
  const stop = useRef<AbortController | null>(null);
  /** X keeps a GIF as an MP4, so these files start on GIF. */
  const gifs = useRef(new WeakSet<File>());
  const fieldId = useId();

  const queue = useFileQueue({
    settings,
    prefs,
    initialTarget: useCallback((kind, file) => (gifs.current.has(file) ? 'gif' : compressTarget(kind, file.name)), []),
    accepts: useCallback((kind) => kind !== 'data', []),
    notification: (done, bad) => ({
      title: t('fc-notify-title', { defaultValue: 'Your files are ready' }),
      body:
        bad > 0
          ? t('fc-notify-body-failed', { defaultValue: '{{done}} converted, {{failed}} could not be.', done, failed: bad })
          : t('fc-notify-body', { defaultValue: '{{done}} converted.', done }),
    }),
    workingTitle: (percent) => t('fc-title-working', { defaultValue: '{{percent}}% converting', percent }),
  });

  const { add } = posts;
  /** Take the posts named in `value`. False when it names none, so a paste of other text stays an ordinary paste. */
  const take = useCallback(
    (value: string): boolean => {
      const { links, unsupported } = findSocialLinks(value);
      if (links.length === 0 && unsupported.length === 0) return false;
      add(links);
      setNote(unsupported.length > 0 ? { kind: 'unsupported', links: unsupported } : null);
      return links.length > 0;
    },
    [add],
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
  const outputs = useMemo(() => new Set<OutputKind>(queue.items.map((i) => TARGETS[i.target].output)), [queue.items]);

  /** Fetch the items one after another, or null when one failed or the visitor stopped it. */
  const collect = async (items: readonly PickedItem[]): Promise<File[] | null> => {
    const controller = new AbortController();
    stop.current = controller;
    setFailed(null);
    const files: File[] = [];
    try {
      for (const [done, one] of items.entries()) {
        const at = (fraction: number) => setFetching({ done, total: items.length, fraction });
        at(0);
        const file = await fetchMedia(one.url, one.stem, { signal: controller.signal, onProgress: (p) => p.total > 0 && at(p.loaded / p.total) });
        if (one.item.kind === 'gif') gifs.current.add(file);
        files.push(file);
      }
      return files;
    } catch (err) {
      if (!controller.signal.aborted) setFailed(err instanceof DownloadError && err.reason === 'missing' ? 'expired' : 'fetch');
      return null;
    } finally {
      setFetching(null);
    }
  };

  const saveOriginals = async (items: readonly PickedItem[]) => {
    const files = await collect(items);
    if (!files || files.length === 0) return;
    if (files.length === 1) return save(files[0]!, files[0]!.name);
    const inputs = await Promise.all(files.map(async (f) => ({ name: f.name, data: new Uint8Array(await f.arrayBuffer()) })));
    const first = items[0]!.post;
    const name = items.every((i) => i.post.id === first.id) ? `${first.author || first.platform}-${first.id}.zip` : 'posts.zip';
    // Media is compressed already, so the ZIP only stores it.
    const [zip] = buildArchive(inputs, 'zip', 0, name);
    save(new Blob([zip!.data as BlobPart], { type: 'application/zip' }), zip!.name);
  };
  const saveOne = (entry: PostEntry, index: number) => {
    const one = itemAt(entry, index);
    if (one) void saveOriginals([one]);
  };
  const convert = async () => {
    const files = await collect(picked);
    if (files) queue.add(files);
  };
  const makeVideo = async (sound: Soundtrack, target: TargetId) => {
    const files = await collect(pictures);
    if (files) queue.addSoundtrack(files, sound, target);
  };

  const busy = fetching !== null;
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
          {t('sd-links-hint', { defaultValue: 'X, Instagram and TikTok. Paste one link, many, or a whole message with links in it.' })}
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
        {note?.kind === 'none' && <FieldError>{t('sd-no-links', { defaultValue: 'No link to an X, Instagram or TikTok post was found.' })}</FieldError>}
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
              <PostView key={entry.key} entry={entry} posts={posts} busy={busy} onSave={saveOne} />
            ))}
          </ul>
          {entries.some((e) => e.post) && (
            <div className="flex flex-wrap items-center gap-3">
              <Button variant="primary" disabled={busy || picked.length === 0} onClick={() => void saveOriginals(picked)}>
                <Download aria-hidden />
                {t('sd-save', { defaultValue: 'Save originals ({{n}})', n: picked.length })}
              </Button>
              <Button disabled={busy || picked.length === 0} onClick={() => void convert()}>
                <FileCog aria-hidden />
                {t('sd-convert', { defaultValue: 'Convert or compress' })}
              </Button>
              {(pictures.length > 0 || musicOpen) && (
                <Button aria-expanded={musicOpen} onClick={() => setMusicOpen((o) => !o)}>
                  <Music aria-hidden />
                  {musicOpen ? t('sd-music-close', { defaultValue: 'Close music' }) : t('sd-music-open', { defaultValue: 'Add music' })}
                </Button>
              )}
            </div>
          )}
          {picked.length > 1 && <p className="t-meta">{t('sd-zip-hint', { defaultValue: 'Several originals are saved together as a ZIP.' })}</p>}
          {fetching && (
            <div className="flex items-center gap-3">
              <p className="t-meta" role="status">
                {t('sd-fetching', { defaultValue: 'Fetching {{n}} of {{total}}', n: fetching.done + 1, total: fetching.total })}
                {fetching.fraction > 0 && ` · ${Math.round(fetching.fraction * 100)}%`}
              </p>
              <Button variant="ghost" size="sm" onClick={() => stop.current?.abort()}>
                <Square aria-hidden />
                {t('fc-stop', { defaultValue: 'Stop' })}
              </Button>
            </div>
          )}
          {failed && (
            <FieldError>
              {failed === 'expired'
                ? t('sd-expired', { defaultValue: 'These posts were opened over an hour ago. Remove them and paste the links again.' })
                : t('sd-fetch-failed', { defaultValue: 'A file could not be fetched. Try again, or pick another size.' })}
            </FieldError>
          )}
        </ToolSection>
      )}

      {musicOpen && pictures.length > 0 && <MusicPanel pictures={pictures} sounds={sounds} busy={busy} onMake={(sound, target) => void makeVideo(sound, target)} />}

      {queue.items.length > 0 && (
        <>
          <ToolSection title={t('fc-files', { defaultValue: 'Files' })}>
            <LoadNotice queue={queue} />
            <QueueList queue={queue} features={{ target: true, clip: true, size: true, crop: true }} />
            <QueueActions queue={queue} againLabel={t('fc-start-again', { defaultValue: 'Convert again' })} startLabel={t('fc-start-convert', { defaultValue: 'Convert' })} />
          </ToolSection>
          <SettingsPanel
            settings={settings}
            onChange={setSettings}
            outputs={outputs}
            sizeLimited={queue.items.every((i) => i.maxBytes != null)}
            hdr={hdrChoice(queue.items, settings)}
            singleFrame={queue.items.some((i) => i.target === 'frame')}
          />
          <ToolSection title={t('fc-when-done', { defaultValue: 'When it is done' })}>
            <QueueOptions prefs={prefs} onChange={setPrefs} />
          </ToolSection>
        </>
      )}

      <p className="t-meta">
        {t('sd-privacy', {
          defaultValue:
            'This server opens the post and passes its files to you, and keeps none of them. X posts are looked up through FxTwitter. Converting happens in this browser.',
        })}
      </p>
      <p className="t-meta">
        {t('sd-rights', { defaultValue: 'Public posts only. The pictures, video and music belong to the people who made them, so ask before you post them again.' })}
      </p>
    </ToolFrame>
  );
}
