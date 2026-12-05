/**
 * SongMetaForm — `/rmhmusic/songs/new`: the details of a new song (title, composer, instrument, tags),
 * which makes a private song with a blank one-part score. The score editor opens on it next. Songs are private until their owner makes them public from the library.
 */
import { useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { blankScore } from '@/lib/rmhmusic/score/blank';
import { MusicXmlError, parseMusicXml } from '@/lib/rmhmusic/score/musicxml';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { createSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';
import { PRIMARY_BUTTON } from '../buttons';
import { Shell } from '../LessonScreen';
import { instrumentName } from './SongGrid';

const FIELD =
  'min-h-11 w-full rounded-app-sm border border-app-border bg-app-surface px-3 text-sm text-app-text placeholder:text-app-text-muted';
// The button sits 6px from the field's edge on every side; `px-3` from FIELD would push it further from the left.
const FILE_FIELD = `${FIELD.replace(' px-3', '')} file:mr-3 file:cursor-pointer file:rounded-app-sm file:border-0 file:bg-app-accent file:h-7 file:px-3 file:text-sm file:font-medium file:text-app-accent-fg p-1.5`;

export function SongMetaForm() {
  const { t } = useTranslation('c-rmhmusic');
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [title, setTitle] = useState('');
  const [composer, setComposer] = useState('');
  const [instrument, setInstrument] = useState<(typeof INSTRUMENTS)[number]>('guitar');
  const [tags, setTags] = useState('');
  const [imported, setImported] = useState<ScoreDoc | null>(null);
  const [notes, setNotes] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function pickFile(file: File | undefined) {
    setImported(null);
    setNotes([]);
    if (!file) return;
    try {
      const r = parseMusicXml(await file.text());
      setImported(r.doc);
      setNotes(r.warnings);
      setError('');
    } catch (err) {
      setError(
        err instanceof MusicXmlError
          ? err.message
          : t('new-import-failed', { defaultValue: "Couldn't read that file." }),
      );
    }
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (title.trim() === '') {
      setError(t('new-title-required', { defaultValue: 'Give the song a title.' }));
      return;
    }
    setBusy(true);
    setError('');
    try {
      const song = await api(createSongApi, {
        body: {
          title: title.trim(),
          composer: composer.trim(),
          instrument,
          tags: tags
            .split(',')
            .map((s) => s.trim())
            .filter(Boolean)
            .slice(0, 8),
          score: imported ?? blankScore(instrument),
          source: 'editor',
        },
      });
      await queryClient.invalidateQueries({ queryKey: ['rmhmusic', 'songbook'] });
      await navigate({ to: '/rmhmusic/songs/$songId/edit', params: { songId: song.id } });
    } catch (err) {
      setError(
        err instanceof HttpError && err.status === 413
          ? t('new-quota', { defaultValue: "You've reached your song limit. Delete a song or upgrade to add more." })
          : t('new-failed', { defaultValue: "Couldn't make the song. Try again." }),
      );
      setBusy(false);
    }
  }

  return (
    <Shell
      title={t('new-title', { defaultValue: 'New song' })}
      back={{ to: '/rmhmusic/songs', label: t('song-back', { defaultValue: 'All songs' }) }}
    >
      <form onSubmit={(e) => void submit(e)} className="rmm-measure space-y-4">
        <label className="block space-y-1 text-sm font-medium text-app-text">
          {t('new-field-title', { defaultValue: 'Title' })}
          <input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={120} required className={FIELD} />
        </label>
        <label className="block space-y-1 text-sm font-medium text-app-text">
          {t('new-field-composer', { defaultValue: 'Composer' })}
          <input value={composer} onChange={(e) => setComposer(e.target.value)} maxLength={120} className={FIELD} />
        </label>
        <label className="block space-y-1 text-sm font-medium text-app-text">
          {t('new-field-instrument', { defaultValue: 'Instrument' })}
          <select
            value={instrument}
            onChange={(e) => setInstrument(e.target.value as (typeof INSTRUMENTS)[number])}
            className={FIELD}
          >
            {INSTRUMENTS.map((i) => (
              <option key={i} value={i}>
                {instrumentName(t, i)}
              </option>
            ))}
          </select>
        </label>
        <label className="block space-y-1 text-sm font-medium text-app-text">
          {t('new-field-tags', { defaultValue: 'Tags (separated by commas)' })}
          <input value={tags} onChange={(e) => setTags(e.target.value)} className={FIELD} />
        </label>
        <label className="block space-y-1 text-sm font-medium text-app-text">
          {t('new-import', { defaultValue: 'Start from a MusicXML file (optional)' })}
          <input
            type="file"
            accept=".xml,.musicxml,application/xml,text/xml"
            onChange={(e) => void pickFile(e.target.files?.[0])}
            className={FILE_FIELD}
          />
        </label>
        {imported && (
          <p role="status" className="text-sm text-app-text-muted">
            {t('new-imported', {
              count: imported.measures.length,
              defaultValue: 'Imported {{count}} measures. You can edit them next.',
            })}{' '}
            {notes.join(' ')}
          </p>
        )}
        <p role="alert" className="min-h-6 text-sm text-app-danger">
          {error}
        </p>
        <button type="submit" disabled={busy} className={PRIMARY_BUTTON}>
          {t('new-create', { defaultValue: 'Create song' })}
        </button>
      </form>
    </Shell>
  );
}
