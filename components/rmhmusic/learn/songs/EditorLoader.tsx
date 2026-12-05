/**
 * EditorLoader: `/rmhmusic/songs/$songId/edit`. Loads the song and hands it to the editor; a song that is
 * not the member's own (or does not exist) says so instead of opening an editor that could not save.
 */
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { getSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { ScoreEditor } from '@/components/rmhmusic/score/ScoreEditor';
import { SECONDARY_BUTTON } from '../buttons';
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
      // The editor's own frame (its two actions, drawn disabled; the toolbar beside the score; the score's sheet) with
      // the title, the toolbar and the score as placeholders.
      <Shell
        title={<span aria-hidden="true" className="app-skeleton inline-block h-9 w-64 max-w-full align-middle" />}
        busy
        wide
        back={back}
        action={
          <div className="flex flex-wrap gap-2">
            <button type="button" disabled className={SECONDARY_BUTTON}>
              {t('ed-export', { defaultValue: 'Export MusicXML' })}
            </button>
            <button type="button" disabled className={SECONDARY_BUTTON}>
              {t('ed-play', { defaultValue: 'Play it' })}
            </button>
          </div>
        }
        aside={<div aria-hidden="true" className="app-skeleton h-72 w-full" />}
      >
        <div aria-hidden="true" className="rmm-sheet min-h-40 p-2">
          <div className="app-skeleton h-36 w-full" />
        </div>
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
