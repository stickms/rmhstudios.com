/**
 * PlaybackControls — Play/Pause, the speed and "repeat this measure", for `usePlayback`. Plain native
 * controls; the speed and the repeat apply from the next play (the speed also while playing).
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { SECONDARY_BUTTON } from '@/components/rmhmusic/learn/buttons';
import type { Cursor } from '@/lib/rmhmusic/score/editor';
import { SPEEDS, type Playback, type Speed } from './usePlayback';

export function PlaybackControls({
  playback,
  from,
}: {
  playback: Playback;
  /** Where Play starts: the editor's cursor. */ from?: Cursor;
}) {
  const { t } = useTranslation('c-rmhmusic');
  const [repeat, setRepeat] = useState(false);
  return (
    <div className="flex flex-wrap items-center gap-3">
      <button
        type="button"
        disabled={!playback.hasNotes}
        onClick={() => (playback.playing ? playback.pause() : playback.play(from, repeat))}
        className={SECONDARY_BUTTON}
      >
        {playback.playing ? t('pb-pause', { defaultValue: 'Pause' }) : t('pb-play', { defaultValue: 'Listen' })}
      </button>
      <label className="flex items-center gap-2 text-sm text-app-text-muted">
        {t('pb-speed', { defaultValue: 'Speed' })}
        <select
          value={playback.speed}
          onChange={(e) => playback.setSpeed(Number(e.target.value) as Speed)}
          className="min-h-11 rounded-app-sm border border-app-border bg-app-surface px-2 text-sm text-app-text"
        >
          {SPEEDS.map((s) => (
            <option key={s} value={s}>
              {`${Math.round(s * 100)}%`}
            </option>
          ))}
        </select>
      </label>
      {from && (
        <label className="flex min-h-11 items-center gap-2 text-sm text-app-text-muted">
          <input type="checkbox" checked={repeat} onChange={(e) => setRepeat(e.target.checked)} />
          {t('pb-repeat', { defaultValue: 'Repeat this measure' })}
        </label>
      )}
      <p role="status" className="min-h-5 w-full text-sm text-app-text-muted">
        {playback.blocked
          ? t('pb-blocked', { defaultValue: "Sound isn't available. Tap Listen again, or check your device's volume." })
          : ''}
      </p>
    </div>
  );
}
