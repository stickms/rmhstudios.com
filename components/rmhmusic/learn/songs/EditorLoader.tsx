/**
 * EditorLoader: `/rmhmusic/songs/$songId/edit`. Loads the song and hands it to the editor; a song that is
 * not the member's own (or does not exist) says so instead of opening an editor that could not save.
 */
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { getSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { ScoreEditor } from '@/components/rmhmusic/score/ScoreEditor';
import { Shell } from '../LessonScreen';

export function EditorLoader({ songId }: { songId: string }) {
  const { t } = useTranslation('c-rmhmusic');
  const query = useQuery({
    queryKey: ['rmhmusic', 'songbook', 'song', songId],
    queryFn: ({ signal }) => api(getSongApi, { params: { id: songId }, signal }),
    retry: false,
    // The editor owns the score while it is open; a background refetch must not replace it.
    staleTime: Number.POSITIVE_INFINITY,
    refetchOnWindowFocus: false,
  });
  const back = { to: '/rmhmusic/songs' as const, label: t('song-back', { defaultValue: 'All songs' }) };
  if (query.isPending)
    return (
      <Shell title="" busy back={back}>
        <div className="app-skeleton h-24 w-full" />
      </Shell>
    );
  if (!query.data?.mine)
    return (
      <Shell title={t('ed-not-yours-title', { defaultValue: "You can't edit this song" })} back={back}>
        <p className="text-app-text-muted">
          {query.isError
            ? t('song-missing', { defaultValue: "This song isn't in the songbook." })
            : t('ed-not-yours', { defaultValue: 'Only the member who made a song can edit it.' })}
        </p>
      </Shell>
    );
  return <ScoreEditor song={query.data} />;
}
