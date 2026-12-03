/**
 * SongLoader: `/rmhmusic/songs/$songId`. Loads the song from the songbook and hands its melody to the
 * play-along (`SongPlayer`). Kept apart from `SongScreen` so the player's own effects stay separate
 * from the page's data fetch.
 */
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { getSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { scoreToSong } from '@/lib/rmhmusic/score/melody';
import { ScoreRenderer } from '@/components/rmhmusic/score/ScoreRenderer';
import { Shell } from '../LessonScreen';
import { SongPlayer } from './SongScreen';

export function SongScreen({ songId }: { songId: string }) {
  const { t } = useTranslation('c-rmhmusic');
  const query = useQuery({
    queryKey: ['rmhmusic', 'songbook', 'song', songId],
    queryFn: ({ signal }) => api(getSongApi, { params: { id: songId }, signal }),
    retry: false,
  });
  const found = query.data;
  const written = useMemo(
    () => (found ? scoreToSong(found.score, { id: found.id, title: found.title, composer: found.composer }) : null),
    [found],
  );
  const notationLabel = (title: string) =>
    t('song-notation-label', {
      title,
      defaultValue: 'The written music of {{title}}',
    });
  const back = {
    to: '/rmhmusic/songs' as const,
    label: t('song-back', {
      defaultValue: 'All songs',
    }),
  };
  if (query.isPending)
    return (
      <Shell title="" busy back={back}>
        <div className="app-skeleton h-24 w-full" />
      </Shell>
    );
  if (found && !written)
    return (
      <Shell title={found.title} back={back}>
        <p className="text-app-text-muted">
          {t('song-no-melody', {
            defaultValue: 'This song has no notes to play along with yet.',
          })}
        </p>
        <ScoreRenderer doc={found.score} label={notationLabel(found.title)} />
      </Shell>
    );
  return (
    <SongPlayer
      written={written}
      notation={found ? <ScoreRenderer doc={found.score} label={notationLabel(found.title)} /> : undefined}
    />
  );
}
