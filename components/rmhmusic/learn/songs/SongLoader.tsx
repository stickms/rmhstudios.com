/**
 * SongLoader: `/rmhmusic/songs/$songId`. Loads the song from the songbook and hands its melody to the
 * play-along (`SongPlayer`). Kept apart from `SongScreen` so the player's own effects stay separate
 * from the page's data fetch.
 */
import { useMemo } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { getSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { scoreToSong } from '@/lib/rmhmusic/score/melody';
import { ScorePlayer } from '@/components/rmhmusic/score/ScorePlayer';
import { ScoreRenderer } from '@/components/rmhmusic/score/ScoreRenderer';
import { SECONDARY_BUTTON } from '../buttons';
import { Shell } from '../LessonScreen';
import { ReportSong } from './ReportSong';
import { SongPendingBody, SongPlayer } from './SongScreen';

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
  const editLink = found?.mine ? (
    <Link to="/rmhmusic/songs/$songId/edit" params={{ songId: found.id }} className={SECONDARY_BUTTON}>
      {t('song-edit', { defaultValue: 'Edit score' })}
    </Link>
  ) : found && found.visibility === 'public' ? (
    <ReportSong songId={found.id} />
  ) : undefined;
  const back = {
    to: '/rmhmusic/songs' as const,
    label: t('song-back', {
      defaultValue: 'All songs',
    }),
  };
  if (query.isPending)
    return (
      <Shell
        title={<span aria-hidden="true" className="app-skeleton inline-block h-9 w-64 max-w-full align-middle" />}
        busy
        back={back}
      >
        <SongPendingBody />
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
        {editLink}
      </Shell>
    );
  return (
    <SongPlayer
      written={written}
      notationAction={editLink}
      notation={found ? <ScorePlayer doc={found.score} label={notationLabel(found.title)} /> : undefined}
    />
  );
}
