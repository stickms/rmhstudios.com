/**
 * ScorePlayer — a score you can listen to: the notation with a cursor that follows the sound, and its
 * controls. Used for a song's "Written music" on the song page.
 */
import { useTranslation } from 'react-i18next';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { PlaybackControls } from './PlaybackControls';
import { ScoreRenderer } from './ScoreRenderer';
import { usePlayback } from './usePlayback';

export function ScorePlayer({ doc, label }: { doc: ScoreDoc; label: string }) {
  const { t } = useTranslation('c-rmhmusic');
  const playback = usePlayback(doc);
  return (
    <div className="space-y-2">
      <PlaybackControls playback={playback} />
      <ScoreRenderer doc={doc} cursor={playback.position} label={label} />
      <p role="status" aria-live="polite" className="sr-only">
        {playback.playing ? t('pb-playing', { defaultValue: 'Playing' }) : ''}
      </p>
    </div>
  );
}
