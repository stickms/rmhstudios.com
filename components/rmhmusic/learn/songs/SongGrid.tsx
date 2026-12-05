/**
 * SongGrid — the library's songs: one card per song (title and composer as written, instrument, tags,
 * who can see it), a single column on a phone and two or three from `lg`. Presentational: the library
 * passes the songs, what to say when there are none, and each card's extra line and actions.
 */
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { SongSummary } from '@/lib/rmhmusic/songbook/songbook-schema';
import { useArrival } from '@/components/ui/arrive';

export function SongGrid({
  songs,
  empty,
  note,
  actions,
  pending = false,
  withActions = actions !== undefined,
}: {
  songs: readonly SongSummary[];
  /** Shown instead of the grid when there are no songs. */
  empty: ReactNode;
  /** A line under the composer (the learner's bests). */
  note?: (song: SongSummary) => ReactNode;
  /** Buttons under the card (visibility, folders, delete). */
  actions?: (song: SongSummary) => ReactNode;
  /**
   * The songs are loading: six cards of the loaded cards' own box (the title, composer and tag lines, the note line and
   * the action bar when the cards have one) instead of nothing, so the grid does not pop in from a 0px div.
   */
  pending?: boolean;
  /** Whether the pending cards carry the action bar (the learner's own songs do). */
  withActions?: boolean;
}) {
  const { t } = useTranslation('c-rmhmusic');
  const arrival = useArrival(!pending);
  if (pending) {
    return (
      <ul aria-hidden="true" className="grid gap-3 lg:grid-cols-2 xl:grid-cols-3">
        {['w-40', 'w-32', 'w-48', 'w-36', 'w-44', 'w-28'].map((w) => (
          <li key={w} className="rmm-sheet flex flex-col">
            <div className="flex min-h-20 flex-1 flex-col items-start justify-center px-4 py-3">
              <span className="flex h-6 items-center">
                <span className={`app-skeleton h-4 ${w}`} />
              </span>
              <span className="flex h-5 items-center">
                <span className="app-skeleton h-3 w-24" />
              </span>
              <span className="mt-1 flex h-5 items-center">
                <span className="app-skeleton h-2.5 w-28" />
              </span>
              {note && <span className="min-h-5" />}
            </div>
            {withActions && (
              <div className="flex min-h-11 flex-wrap items-center gap-1 border-t border-app-border px-2">
                <span className="app-skeleton h-3.5 w-16" />
                <span className="app-skeleton h-3.5 w-16" />
              </div>
            )}
          </li>
        ))}
      </ul>
    );
  }
  if (songs.length === 0) return <div className="rmm-measure text-sm leading-6 text-app-text-muted">{empty}</div>;
  return (
    <ul className={`grid gap-3 lg:grid-cols-2 xl:grid-cols-3 ${arrival ?? ''}`}>
      {songs.map((song) => (
        <li key={song.id} className="rmm-sheet flex flex-col">
          <Link
            to="/rmhmusic/songs/$songId"
            params={{
              songId: song.id,
            }}
            className="flex min-h-20 flex-1 flex-col items-start justify-center rounded-app-sm px-4 py-3 text-start transition-colors hover:bg-app-surface-hover"
          >
            <span className="text-base leading-6 break-words text-app-text">{song.title}</span>
            {song.composer && (
              <span className="text-sm leading-5 break-words text-app-text-muted">{song.composer}</span>
            )}
            <span className="mt-1 text-xs leading-5 text-app-text-muted">
              {[
                instrumentName(t, song.instrument),
                song.mine
                  ? song.visibility === 'public'
                    ? t('visibility-public', {
                        defaultValue: 'Public',
                      })
                    : t('visibility-private', {
                        defaultValue: 'Private',
                      })
                  : null,
                ...song.tags,
              ]
                .filter(Boolean)
                .join(' · ')}
            </span>
            {/* The line's box is there while the bests load, so they arrive without moving the card. */}
            {note && <span className="min-h-5 text-sm leading-5 text-app-text-muted">{note(song)}</span>}
          </Link>
          {actions && (
            <div className="flex flex-wrap items-center gap-1 border-t border-app-border px-2">{actions(song)}</div>
          )}
        </li>
      ))}
    </ul>
  );
}

type T = ReturnType<typeof useTranslation>['t'];

/** Literal keys, one per instrument, so the extractor finds them. */
export function instrumentName(t: T, instrument: SongSummary['instrument']): string {
  switch (instrument) {
    case 'guitar':
      return t('instrument-guitar', { defaultValue: 'Guitar' });
    case 'bass':
      return t('instrument-bass', { defaultValue: 'Bass' });
    case 'piano':
      return t('instrument-piano', { defaultValue: 'Piano' });
    case 'voice':
      return t('instrument-voice', { defaultValue: 'Voice' });
    case 'ukulele':
      return t('instrument-ukulele', { defaultValue: 'Ukulele' });
    case 'other':
      return t('instrument-other', { defaultValue: 'Other' });
  }
}
