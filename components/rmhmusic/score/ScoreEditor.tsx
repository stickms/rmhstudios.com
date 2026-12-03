/**
 * ScoreEditor — `/rmhmusic/songs/<id>/edit`: write and change a song's score. The page is wide from `lg`
 * with the toolbar as a side panel; the score is the main column. Everything is reachable from the
 * keyboard (`editor-keys.ts`) and from the toolbar's buttons, and a tap or click on the score moves the
 * cursor to the note under it. The screen reader hears where the cursor is after every move.
 *
 * Changes save by themselves a few seconds after the last edit (`useScoreAutosave`).
 */
import { useMemo, useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { eventAt, layoutScore } from '@/lib/rmhmusic/score/layout';
import { keyToAction } from '@/lib/rmhmusic/score/editor-keys';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { updateSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import type { SongFull } from '@/lib/rmhmusic/songbook/songbook-schema';
import { SECONDARY_BUTTON } from '@/components/rmhmusic/learn/buttons';
import { Shell } from '@/components/rmhmusic/learn/LessonScreen';
import { describeCursor } from './editor-text';
import { EditorToolbar } from './EditorToolbar';
import { toMusicXml } from '@/lib/rmhmusic/score/musicxml';
import { PlaybackControls } from './PlaybackControls';
import { ScoreRenderer } from './ScoreRenderer';
import { useElementWidth } from './useElementWidth';
import { usePlayback } from './usePlayback';
import { useScoreAutosave } from './useScoreAutosave';
import { useScoreEditor } from './useScoreEditor';

export function ScoreEditor({ song }: { song: SongFull }) {
  const { t } = useTranslation('c-rmhmusic');
  const ed = useScoreEditor(song.score);
  const { state, doc, dispatch } = ed;
  const playback = usePlayback(doc);
  const surface = useRef<HTMLDivElement>(null);
  const width = useElementWidth(surface);
  const layout = useMemo(() => (width > 0 ? layoutScore(doc, width) : null), [doc, width]);
  const { status, saveNow } = useScoreAutosave({
    doc,
    dirty: ed.dirty,
    save: async (d: ScoreDoc) => {
      await api(updateSongApi, { params: { id: song.id }, body: { score: d } });
    },
    onSaved: (d) => dispatch({ type: 'markSaved', doc: d }),
  });

  const shownLabel = t('ed-surface-label', {
    title: song.title,
    defaultValue: 'Score editor for {{title}}. Press A to G to write notes.',
  });

  return (
    <Shell
      title={song.title}
      wide
      back={{ to: '/rmhmusic/songs', label: t('song-back', { defaultValue: 'All songs' }) }}
      action={
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            className={SECONDARY_BUTTON}
            onClick={() => {
              const url = URL.createObjectURL(
                new Blob([toMusicXml(doc, { title: song.title, composer: song.composer })], {
                  type: 'application/xml',
                }),
              );
              const a = document.createElement('a');
              a.href = url;
              a.download = `${song.title.replace(/[^\w -]+/g, '').trim() || 'song'}.musicxml`;
              a.click();
              URL.revokeObjectURL(url);
            }}
          >
            {t('ed-export', { defaultValue: 'Export MusicXML' })}
          </button>
          <Link to="/rmhmusic/songs/$songId" params={{ songId: song.id }} className={SECONDARY_BUTTON}>
            {t('ed-play', { defaultValue: 'Play it' })}
          </Link>
        </div>
      }
      aside={
        <EditorToolbar
          state={state}
          doc={doc}
          canUndo={ed.canUndo}
          canRedo={ed.canRedo}
          status={status}
          dispatch={dispatch}
          onSaveNow={saveNow}
        />
      }
    >
      <div
        ref={surface}
        role="application"
        tabIndex={0}
        aria-label={shownLabel}
        className="rmm-sheet min-h-40 p-2 focus-visible:outline-2 focus-visible:outline-app-accent"
        onKeyDown={(e) => {
          const target = e.target as HTMLElement;
          if (target.closest('input, select, textarea, button')) return;
          const action = keyToAction(e);
          if (!action) return;
          e.preventDefault();
          dispatch(action);
        }}
        onClick={(e) => {
          if (!layout) return;
          const r = e.currentTarget.getBoundingClientRect();
          const hit = eventAt(
            layout,
            e.clientX - r.left - e.currentTarget.clientLeft - 8,
            e.clientY - r.top - e.currentTarget.clientTop - 8,
          );
          if (hit) dispatch({ type: 'moveCursorTo', measure: hit.measure, event: hit.event });
          e.currentTarget.focus();
        }}
      >
        <ScoreRenderer
          doc={doc}
          width={width > 16 ? width - 16 : undefined}
          cursor={playback.position ?? state.cursor}
          label={shownLabel}
        />
      </div>
      <PlaybackControls playback={playback} from={state.cursor} />
      <p role="status" aria-live="polite" className="sr-only">
        {describeCursor(t, doc, state.cursor)}
      </p>
      <p className="rmm-measure min-h-6 text-sm leading-6 text-app-text-muted">
        {ed.flagged.length > 0
          ? t('ed-flagged', {
              count: ed.flagged.length,
              first: ed.flagged[0]! + 1,
              defaultValue: '{{count}} measures do not add up to the time signature; the first is measure {{first}}.',
              defaultValue_one: 'Measure {{first}} does not add up to the time signature.',
            })
          : ''}
      </p>
    </Shell>
  );
}
