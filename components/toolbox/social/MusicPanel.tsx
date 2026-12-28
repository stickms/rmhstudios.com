import { useEffect, useRef, useState } from 'react';
import { Clapperboard, Upload } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { FieldError, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { LabeledSelect } from '@/components/toolbox/fields';
import { SOUNDTRACK_TARGETS } from '@/lib/toolbox/convert/ffmpeg-args';
import { TARGETS, type TargetId } from '@/lib/toolbox/convert/formats';
import { hasSound } from '@/lib/toolbox/social/file-type';
import { ClipEditor } from '../convert/ui/ClipEditor';
import type { Soundtrack } from '../convert/run-job';
import { acceptsFile } from '@/lib/toolbox/clipboard-files';
import { useFilePaste } from '../use-file-paste';
import { fetchMedia, type PickedItem, type SoundChoice } from './media-files';
import { PLATFORM_NAME } from './PostView';

const OWN_FILE = 'file';
const SOUND_FILES = 'audio/*,video/*';
/** What a new sound is cut to: the length these apps play over a picture. */
const DEFAULT_SECONDS = 15;

/** A sound's length in seconds, or null when the browser cannot play it. */
function soundLength(file: File): Promise<number | null> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(file);
    const audio = new Audio();
    const done = (seconds: number | null) => {
      URL.revokeObjectURL(url);
      resolve(seconds);
    };
    audio.preload = 'metadata';
    audio.onloadedmetadata = () => done(Number.isFinite(audio.duration) ? audio.duration : null);
    audio.onerror = () => done(null);
    audio.src = url;
  });
}

/**
 * Pictures over part of a song, as a video. The sound is the post's own where the platform hands it out (TikTok does,
 * Instagram names the song and keeps the file), the sound of any video or post on the page, or a file. The part to play
 * is chosen in the clipper's editor, and the pictures share its length equally.
 */
export function MusicPanel({
  pictures,
  sounds,
  busy,
  onMake,
}: {
  pictures: readonly PickedItem[];
  sounds: readonly SoundChoice[];
  busy: boolean;
  onMake: (sound: Soundtrack, target: TargetId) => void;
}) {
  const { t } = useTranslation('toolbox');
  const own = sounds.find((s) => s.from.kind === 'music' && pictures.some((p) => p.post.id === s.post.id));
  const [choice, setChoice] = useState<string>(own?.id ?? sounds[0]?.id ?? OWN_FILE);
  const [file, setFile] = useState<File | null>(null);
  const [length, setLength] = useState<number | null>(null);
  const [state, setState] = useState<'idle' | 'loading' | 'failed' | 'silent'>('idle');
  const [trim, setTrim] = useState<{ start: number | null; end: number | null }>({ start: null, end: null });
  const [fadeOut, setFadeOut] = useState(true);
  const [target, setTarget] = useState<TargetId>('mp4');
  const input = useRef<HTMLInputElement>(null);
  const picked = sounds.find((s) => s.id === choice);
  const source = picked ? choice : OWN_FILE;

  const take = async (next: File, live: () => boolean = () => true) => {
    const silent = !hasSound(new Uint8Array(await next.arrayBuffer()));
    const seconds = silent ? null : await soundLength(next);
    if (!live()) return;
    if (silent) {
      setFile(null);
      return setState('silent');
    }
    setFile(next);
    setLength(seconds);
    setTrim({ start: null, end: seconds == null || seconds > DEFAULT_SECONDS ? DEFAULT_SECONDS : null });
    setState('idle');
  };

  // A phone has no Paste button here: browsers hand a page pictures and text from the clipboard, never a sound.
  useFilePaste((files) => {
    const next = files.find((f) => acceptsFile(f, SOUND_FILES));
    if (next) void take(next);
  }, source === OWN_FILE);

  const url = picked?.url;
  const stem = picked?.stem;
  useEffect(() => {
    setFile(null);
    if (!url || !stem) return setState('idle');
    const stop = new AbortController();
    setState('loading');
    fetchMedia(url, stem, { sound: true, signal: stop.signal })
      .then((next) => take(next, () => !stop.signal.aborted))
      .catch(() => {
        if (!stop.signal.aborted) setState('failed');
      });
    return () => stop.abort();
  }, [url, stem]);

  const start = trim.start ?? 0;
  // A typed end past the sound's own is its end.
  const end = trim.end != null && length != null ? Math.min(trim.end, length) : (trim.end ?? length);
  const seconds = end == null ? 0 : Math.round((end - start) * 10) / 10;
  // The song an Instagram post names, when there is one, so the right file can be found.
  const named = pictures.find((p) => p.post.sound?.title && !p.post.sound.url)?.post;
  const instagram = pictures.some((p) => p.post.platform === 'instagram');

  return (
    <ToolSection title={t('sd-music', { defaultValue: 'Music for the pictures' })}>
      <LabeledSelect
        label={t('sd-music-source', { defaultValue: 'Sound' })}
        value={source}
        onChange={setChoice}
        options={[
          ...sounds.map((s) => ({
            value: s.id,
            label:
              s.from.kind === 'music'
                ? [s.from.sound.title || t('sd-music-untitled', { defaultValue: 'Sound of the post' }), s.from.sound.artist].filter(Boolean).join(' · ')
                : t('sd-music-of-video', { defaultValue: 'Sound of video {{n}} by @{{author}}', n: s.from.number, author: s.from.author }),
          })),
          { value: OWN_FILE, label: t('sd-music-file', { defaultValue: 'An audio or video file' }) },
        ]}
      />
      {instagram && source === OWN_FILE && (
        <p className="t-meta">
          {named?.sound
            ? t('sd-music-named', {
                defaultValue: 'This post plays {{title}} by {{artist}}. Instagram does not hand out the song, so add a file of it, or paste a link to a reel or TikTok that uses it.',
                title: named.sound.title,
                artist: named.sound.artist,
              })
            : t('sd-music-instagram', {
                defaultValue: 'Instagram does not hand out the song on a picture post. Add a file of it, or paste a link to a reel or TikTok that uses it.',
              })}
        </p>
      )}
      {source === OWN_FILE && (
        <div className="flex flex-wrap items-center gap-3">
          <Button onClick={() => input.current?.click()}>
            <Upload aria-hidden />
            {t('sd-music-choose', { defaultValue: 'Choose a file' })}
          </Button>
          {file && <span className="t-meta min-w-0 truncate">{file.name}</span>}
          <Input
            ref={input}
            type="file"
            accept={SOUND_FILES}
            tabIndex={-1}
            aria-hidden
            className="sr-only"
            onChange={(e) => {
              const next = e.target.files?.[0];
              if (next) void take(next);
              e.target.value = '';
            }}
          />
        </div>
      )}
      {state === 'loading' && (
        <p className="t-meta" role="status">
          {t('sd-music-loading', { defaultValue: 'Fetching the sound' })}
        </p>
      )}
      {state === 'failed' && picked && (
        <FieldError>
          {t('sd-music-failed', { defaultValue: '{{platform}} did not send this sound. Choose another one.', platform: PLATFORM_NAME[picked.post.platform] })}
        </FieldError>
      )}
      {state === 'silent' && <FieldError>{t('sd-music-silent', { defaultValue: 'This video has no sound. Choose another one.' })}</FieldError>}
      {file && (
        <>
          <ClipEditor file={file} kind="audio" value={{ trim, fastCut: false }} allowFastCut={false} onChange={(v) => setTrim(v.trim)} />
          <ToolSwitch label={t('sd-music-fade', { defaultValue: 'Fade out at the end' })} checked={fadeOut} onCheckedChange={setFadeOut} />
          <div className="flex flex-wrap items-end gap-3">
            <div className="min-w-40">
              <LabeledSelect
                label={t('fc-save-as', { defaultValue: 'Save as' })}
                value={target}
                onChange={setTarget}
                options={SOUNDTRACK_TARGETS.map((id) => ({ value: id, label: TARGETS[id].label }))}
              />
            </div>
            <Button
              variant="primary"
              disabled={busy || pictures.length === 0 || seconds < 0.5}
              onClick={() => onMake({ file, start, seconds, fadeOut }, target)}
            >
              <Clapperboard aria-hidden />
              {t('sd-music-make', { defaultValue: 'Make video' })}
            </Button>
          </div>
          {seconds >= 0.5 && (
            <p className="t-meta" aria-live="polite">
              {t('sd-music-share', {
                defaultValue_one: '{{count}} picture for {{seconds}} seconds',
                defaultValue_other: '{{count}} pictures, {{seconds}} seconds each',
                count: pictures.length,
                seconds: Math.round((seconds / Math.max(1, pictures.length)) * 10) / 10,
              })}
            </p>
          )}
        </>
      )}
    </ToolSection>
  );
}
