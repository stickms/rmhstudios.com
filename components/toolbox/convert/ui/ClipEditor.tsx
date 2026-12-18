import { useEffect, useId, useRef, useState } from 'react';
import { Play, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Slider } from '@/components/ui/slider';
import { LabeledInput } from '@/components/toolbox/fields';
import { ToolSwitch } from '@/components/toolbox/ToolFrame';
import type { InputKind } from '@/lib/toolbox/convert/formats';
import { gifDuration } from '@/lib/toolbox/convert/gif';
import { formatClock, parseTime } from '@/lib/toolbox/convert/settings';

export interface ClipValue {
  trim: { start: number | null; end: number | null };
  fastCut: boolean;
}

/** Seconds as the field shows them: `m:ss.s`, or empty for "the file's own". */
function fieldText(seconds: number | null): string {
  if (seconds == null) return '';
  const whole = Math.floor(seconds);
  const tenth = Math.round((seconds - whole) * 10);
  return tenth ? `${formatClock(whole)}.${tenth}` : formatClock(whole);
}

/**
 * Choosing the part of a video, sound or GIF to keep: the file plays in the browser's own player, a two-thumb range
 * sets the start and end, typed times do the same, and two buttons take the player's position. "Play the clip" plays
 * only the chosen part. A file the browser cannot play (MKV in Safari, AVI) still takes typed times.
 */
export function ClipEditor({
  file,
  kind,
  value,
  onChange,
  allowFastCut = true,
}: {
  file: File;
  kind: InputKind;
  value: ClipValue;
  onChange: (value: ClipValue) => void;
  allowFastCut?: boolean;
}) {
  const { t } = useTranslation('toolbox');
  const [url, setUrl] = useState<string | null>(null);
  const [duration, setDuration] = useState<number | null>(null);
  const [unplayable, setUnplayable] = useState(false);
  const [playing, setPlaying] = useState(false);
  const [startText, setStartText] = useState(fieldText(value.trim.start));
  const [endText, setEndText] = useState(fieldText(value.trim.end));
  const media = useRef<HTMLVideoElement & HTMLAudioElement>(null);
  const rangeId = useId();

  useEffect(() => {
    const next = URL.createObjectURL(file);
    setUrl(next);
    setDuration(null);
    setUnplayable(false);
    // An <img> does not say how long a GIF plays, so read it from the frame delays.
    let live = true;
    if (kind === 'animation') {
      void file.arrayBuffer().then((buf) => {
        const seconds = gifDuration(new Uint8Array(buf));
        if (live && seconds != null) setDuration(seconds);
      });
    }
    return () => {
      live = false;
      URL.revokeObjectURL(next);
    };
  }, [file, kind]);

  // Keep the fields in step when the range or a button moves the times.
  useEffect(() => {
    setStartText(fieldText(value.trim.start));
    setEndText(fieldText(value.trim.end));
  }, [value.trim.start, value.trim.end]);

  const start = value.trim.start ?? 0;
  const end = value.trim.end ?? duration;
  const setTrim = (next: { start: number | null; end: number | null }) => {
    // A start of 0 and an end at the file's end are "the whole file", so the job adds no cut for them.
    const s = next.start != null && next.start > 0.05 ? Math.round(next.start * 10) / 10 : null;
    const e = next.end != null && (duration == null || next.end < duration - 0.05) ? Math.round(next.end * 10) / 10 : null;
    onChange({ ...value, trim: { start: s, end: e } });
  };

  const startValid = startText.trim() === '' || Number.isFinite(parseTime(startText));
  const endValid = endText.trim() === '' || Number.isFinite(parseTime(endText));
  const ordered = end == null || start < end;

  const playClip = () => {
    const el = media.current;
    if (!el) return;
    if (playing) {
      el.pause();
      return;
    }
    el.currentTime = start;
    void el.play();
  };

  useEffect(() => {
    const el = media.current;
    if (!el) return;
    const onTime = () => {
      if (playing && end != null && el.currentTime >= end) el.pause();
    };
    const onPause = () => setPlaying(false);
    const onPlay = () => setPlaying(true);
    el.addEventListener('timeupdate', onTime);
    el.addEventListener('pause', onPause);
    el.addEventListener('play', onPlay);
    return () => {
      el.removeEventListener('timeupdate', onTime);
      el.removeEventListener('pause', onPause);
      el.removeEventListener('play', onPlay);
    };
  }, [playing, end]);

  const here = () => media.current?.currentTime ?? 0;
  const canPlay = kind !== 'animation' && !unplayable;

  return (
    <div className="flex flex-col gap-4">
      {url && kind === 'video' && (
        <video
          ref={media}
          src={url}
          controls
          playsInline
          preload="metadata"
          className="max-h-[50vh] w-full rounded-site"
          onLoadedMetadata={(e) => Number.isFinite(e.currentTarget.duration) && setDuration(e.currentTarget.duration)}
          onError={() => setUnplayable(true)}
        />
      )}
      {url && kind === 'audio' && (
        <audio
          ref={media}
          src={url}
          controls
          preload="metadata"
          className="w-full"
          onLoadedMetadata={(e) => Number.isFinite(e.currentTarget.duration) && setDuration(e.currentTarget.duration)}
          onError={() => setUnplayable(true)}
        />
      )}
      {url && kind === 'animation' && (
        <img src={url} alt={t('fc-clip-preview', { defaultValue: 'The GIF being clipped' })} className="max-h-[40vh] max-w-full self-start rounded-site" />
      )}
      {unplayable && (
        <p className="t-meta">{t('fc-clip-unplayable', { defaultValue: 'This browser cannot play this file, so type the start and end times.' })}</p>
      )}
      {kind === 'animation' && (
        <p className="t-meta">
          {duration != null
            ? t('fc-clip-gif-hint-range', { defaultValue: 'The preview plays the whole GIF. Drag the range or type the times.' })
            : t('fc-clip-gif-hint', { defaultValue: 'Type the start and end in seconds. A GIF plays from its first frame.' })}
        </p>
      )}

      {duration != null && (
        <div className="flex flex-col gap-2">
          <span id={rangeId} className="t-label">
            {t('fc-clip-range', { defaultValue: 'Part to keep' })}
          </span>
          <Slider
            value={[start, end ?? duration]}
            min={0}
            max={Math.max(0.1, Math.round(duration * 10) / 10)}
            step={0.1}
            minStepsBetweenThumbs={1}
            onValueChange={([s, e]) => setTrim({ start: s ?? 0, end: e ?? duration })}
            aria-labelledby={rangeId}
          />
        </div>
      )}

      <div className="grid gap-4 sm:grid-cols-2">
        <div className="flex flex-col gap-2">
          <LabeledInput
            label={t('fc-clip-start', { defaultValue: 'Start' })}
            value={startText}
            onChange={(text) => {
              setStartText(text);
              const s = parseTime(text);
              if (s == null || Number.isFinite(s)) setTrim({ start: s, end: value.trim.end });
            }}
            placeholder="0:00"
            invalid={!startValid || !ordered}
            mono
          />
          {canPlay && (
            <Button variant="ghost" size="sm" className="self-start" onClick={() => setTrim({ start: here(), end: value.trim.end })}>
              {t('fc-clip-start-here', { defaultValue: 'Start here' })}
            </Button>
          )}
        </div>
        <div className="flex flex-col gap-2">
          <LabeledInput
            label={t('fc-clip-end', { defaultValue: 'End' })}
            value={endText}
            onChange={(text) => {
              setEndText(text);
              const e = parseTime(text);
              if (e == null || Number.isFinite(e)) setTrim({ start: value.trim.start, end: e });
            }}
            placeholder={duration != null ? fieldText(duration) : t('fc-clip-end-placeholder', { defaultValue: 'End of file' })}
            invalid={!endValid || !ordered}
            mono
          />
          {canPlay && (
            <Button variant="ghost" size="sm" className="self-start" onClick={() => setTrim({ start: value.trim.start, end: here() })}>
              {t('fc-clip-end-here', { defaultValue: 'End here' })}
            </Button>
          )}
        </div>
      </div>
      {(!startValid || !endValid) && (
        <p role="alert" className="t-body text-site-danger">
          {t('fc-clip-bad-time', { defaultValue: 'Write times as seconds (90) or minutes and seconds (1:30).' })}
        </p>
      )}
      {startValid && endValid && !ordered && (
        <p role="alert" className="t-body text-site-danger">
          {t('fc-clip-order', { defaultValue: 'The end must come after the start.' })}
        </p>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="t-body text-site-text-muted" aria-live="polite">
          {end != null
            ? t('fc-clip-length', { defaultValue: 'Clip length {{len}}', len: formatClock(Math.max(0, end - start)) })
            : t('fc-clip-length-open', { defaultValue: 'From {{start}} to the end', start: formatClock(start) })}
        </p>
        {canPlay && (
          <Button variant="default" size="sm" onClick={playClip}>
            {playing ? <Square aria-hidden /> : <Play aria-hidden />}
            {playing ? t('fc-clip-stop', { defaultValue: 'Stop' }) : t('fc-clip-play', { defaultValue: 'Play the clip' })}
          </Button>
        )}
      </div>

      {allowFastCut && (
        <div className="flex flex-col gap-1">
          <ToolSwitch
            label={t('fc-clip-fast', { defaultValue: 'Fast cut, without re-encoding' })}
            checked={value.fastCut}
            onCheckedChange={(fastCut) => onChange({ ...value, fastCut })}
          />
          <p className="t-meta">
            {t('fc-clip-fast-hint', {
              defaultValue: 'Instant and lossless, but the clip starts at the nearest keyframe before the start, which can be a second or two early. Format and size settings do not apply.',
            })}
          </p>
        </div>
      )}
    </div>
  );
}
