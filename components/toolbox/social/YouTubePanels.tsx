import { useEffect, useId, useRef, useState } from 'react';
import { Bookmark, ExternalLink } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { LabeledSelect } from '@/components/toolbox/fields';
import { LARGE_FILE_BYTES, TARGETS } from '@/lib/toolbox/convert/formats';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { containersFor, pickedStreams, type AudioStream, type StreamChange, type StreamSet, type VideoStream } from '@/lib/toolbox/social/streams';
import { bookmarklet } from '@/lib/toolbox/social/youtube-tab';

/** The formats' own names, which are not translated. */
const CODEC_NAME: Record<VideoStream['codec'] | AudioStream['codec'], string> = { h264: 'H.264', vp9: 'VP9', av1: 'AV1', aac: 'AAC', opus: 'Opus' };
const NONE = 'none';

/** Sizes and format names read left to right in every language; without this an Arabic page puts `129 kbps` in pieces. */
const ltr = (...parts: string[]) => `\u2066${parts.join(' · ')}\u2069`;

const videoLabel = (v: VideoStream) => ltr(v.label, CODEC_NAME[v.codec], formatBytes(v.bytes));

function audioLabel(t: TFunction, a: AudioStream): string {
  const rate = t('sd-yt-kbps', { ns: 'toolbox', defaultValue: '{{n}} kbps', n: Math.round(a.bitrate / 1000) });
  const details = ltr(rate, a.channels > 2 ? `${CODEC_NAME[a.codec]} ${a.channels - 1}.1` : CODEC_NAME[a.codec], formatBytes(a.bytes));
  return a.track ? `${a.track} · ${details}` : details;
}

/** The picture, the sound and the file they are joined into, for a video that keeps them apart. */
export function StreamPicker({ set, disabled, onChange }: { set: StreamSet; disabled: boolean; onChange: (change: StreamChange) => void }) {
  const { t } = useTranslation('toolbox');
  const { pick } = set;
  const { video, audio } = pickedStreams(set);
  const containers = containersFor(video?.codec ?? null, audio?.codec ?? null);
  const change = (next: StreamChange) => !disabled && onChange(next);
  return (
    <fieldset disabled={disabled} className="flex min-w-0 flex-col gap-3">
      <div className="grid gap-3 sm:grid-cols-2">
        <LabeledSelect
          label={t('sd-yt-video', { defaultValue: 'Video quality' })}
          value={pick.video ?? NONE}
          onChange={(key) => change({ video: key === NONE ? null : key })}
          options={[
            ...set.video.map((v) => ({ value: v.key, label: videoLabel(v) })),
            ...(set.audio.length > 0 ? [{ value: NONE, label: t('sd-yt-no-video', { defaultValue: 'No video, sound only' }) }] : []),
          ]}
        />
        <LabeledSelect
          label={t('sd-yt-audio', { defaultValue: 'Sound quality' })}
          value={pick.audio ?? NONE}
          onChange={(key) => change({ audio: key === NONE ? null : key })}
          options={[
            ...set.audio.map((a) => ({ value: a.key, label: audioLabel(t, a) })),
            ...(set.video.length > 0 ? [{ value: NONE, label: t('sd-yt-no-audio', { defaultValue: 'No sound' }) }] : []),
          ]}
        />
        {containers.length > 1 && (
          <LabeledSelect
            label={t('sd-yt-container', { defaultValue: 'Original file type' })}
            value={pick.container}
            onChange={(container) => change({ container })}
            options={containers.map((id) => ({ value: id, label: TARGETS[id].label }))}
          />
        )}
      </div>
      <p className="t-meta">
        {t('sd-yt-lossless', { defaultValue: 'Video and sound are joined on this device exactly as YouTube has them. H.264 with AAC in an MP4 plays almost anywhere.' })}
      </p>
      {(video?.bytes ?? 0) + (audio?.bytes ?? 0) > LARGE_FILE_BYTES && (
        <p className="t-meta">{t('sd-yt-large', { defaultValue: 'Over 1 GB may be more than the browser can hold in memory. Pick a smaller size if it fails.' })}</p>
      )}
    </fieldset>
  );
}

/**
 * YouTube turns this server away and lets no other site's page read it, so the visitor's own tab does the fetching. This
 * is how they get the bookmark that links the two (`youtube-tab.ts`).
 */
export function YouTubeSetup({ url }: { url: string }) {
  const { t } = useTranslation('toolbox');
  const link = useRef<HTMLAnchorElement>(null);
  const hint = useId();
  const [address, setAddress] = useState('');
  const blocked = t('sd-yt-blocked', { defaultValue: 'The browser stopped the downloader from opening. Allow pop-ups for YouTube, then press the bookmark again.' });
  useEffect(() => setAddress(bookmarklet(location.origin, blocked)), [blocked]);
  // React refuses a `javascript:` address, which is what a bookmark that does something is, so it takes the place of the
  // plain one here. Pressed on this site rather than dragged, it does nothing, which the hint under it says.
  useEffect(() => link.current?.setAttribute('href', address), [address]);
  return (
    <div className="flex flex-col items-start gap-3">
      <p className="t-body">{t('sd-yt-intro', { defaultValue: 'YouTube only sends videos to your own browser, so a bookmark links it to this page. On a computer:' })}</p>
      <ol className="t-body flex list-decimal flex-col gap-3 ps-5">
        <li>
          <div className="flex flex-col items-start gap-2">
            {t('sd-yt-step-drag', { defaultValue: 'Once: drag this button to your bookmarks bar. If the bar is hidden, press Ctrl+Shift+B, or Command+Shift+B on a Mac.' })}
            <div className="flex flex-wrap items-center gap-2">
              <Button asChild>
                <a ref={link} href={url} className="cursor-grab" aria-describedby={hint}>
                  <Bookmark aria-hidden />
                  RMH Downloader
                </a>
              </Button>
              <CopyButton value={address} size="sm" toastOnCopy>
                {t('sd-yt-copy', { defaultValue: 'Copy its address' })}
              </CopyButton>
            </div>
            <span id={hint} className="t-meta">
              {t('sd-yt-drag-hint', { defaultValue: 'It works from the bookmarks bar, not here. You can also make a new bookmark and paste the copied address into it.' })}
            </span>
          </div>
        </li>
        <li>
          <div className="flex flex-col items-start gap-2">
            {t('sd-yt-step-open', { defaultValue: 'Open the video on YouTube.' })}
            <Button asChild>
              <a href={url} target="_blank" rel="noopener noreferrer">
                <ExternalLink aria-hidden />
                {t('sd-yt-open', { defaultValue: 'Open on YouTube' })}
              </a>
            </Button>
          </div>
        </li>
        <li>{t('sd-yt-step-press', { defaultValue: 'Press the bookmark there. The video opens in a new downloader tab. Keep the YouTube tab open until it is saved.' })}</li>
      </ol>
      <p className="t-meta">
        {t('sd-yt-private', {
          defaultValue: 'The bookmark only fetches videos from YouTube for this page. It does not read or send your YouTube account, and nothing goes through our server.',
        })}
      </p>
    </div>
  );
}
