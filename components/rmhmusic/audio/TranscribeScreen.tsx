/**
 * TranscribeScreen — `/rmhmusic/songs/transcribe`: turn a recording into a draft score, entirely on this device.
 * The member picks an audio file and a stretch of it (30, 60 or 120 seconds), names the tempo and meter they hear,
 * and Basic Pitch finds the notes. The draft is a guess (tab above all), shown for checking, and saved as a private
 * song only when the member chooses; the editor opens on it. No upload, no limit.
 */
import { useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ScoreRenderer } from '@/components/rmhmusic/score/ScoreRenderer';
import { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';
import { PRIMARY_BUTTON, SECONDARY_BUTTON } from '../learn/buttons';
import { Shell } from '../learn/LessonScreen';
import { instrumentName } from '../learn/songs/SongGrid';
import { LENGTHS, useTranscribe, type Source } from './useTranscribe';

const FIELD =
  'min-h-11 w-full rounded-app-sm border border-app-border bg-app-surface px-3 text-sm text-app-text placeholder:text-app-text-muted';
// The button sits 6px from the field's edge on every side; `px-3` from FIELD would push it further from the left.
const FILE_FIELD = `${FIELD.replace(' px-3', '')} file:mr-3 file:cursor-pointer file:rounded-app-sm file:border-0 file:bg-app-accent file:h-7 file:px-3 file:text-sm file:font-medium file:text-app-accent-fg p-1.5`;

export function TranscribeScreen() {
  const { t } = useTranslation('c-rmhmusic');
  const navigate = useNavigate();
  const tr = useTranscribe();
  const [title, setTitle] = useState('');
  const [composer, setComposer] = useState('');
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState('');
  const maxStart = Math.max(0, Math.floor(tr.duration - 5));
  const working = tr.phase === 'working';

  async function save(e: React.FormEvent) {
    e.preventDefault();
    if (title.trim() === '') {
      setSaveError(t('new-title-required', { defaultValue: 'Give the song a title.' }));
      return;
    }
    setSaving(true);
    setSaveError('');
    try {
      const id = await tr.save({ title: title.trim(), composer: composer.trim() });
      if (id) await navigate({ to: '/rmhmusic/songs/$songId/edit', params: { songId: id } });
    } catch {
      setSaveError(t('new-failed', { defaultValue: "Couldn't make the song. Try again." }));
      setSaving(false);
    }
  }

  return (
    <Shell
      title={t('tr-title', { defaultValue: 'Transcribe a recording' })}
      wide
      back={{ to: '/rmhmusic/songs', label: t('song-back', { defaultValue: 'All songs' }) }}
    >
      <div className="rmm-measure space-y-4">
        <p className="text-sm leading-6 text-app-text-muted">
          {t('tr-intro', {
            defaultValue:
              'Choose a recording and a stretch of it. The notes are found on your device: nothing is uploaded and there is no limit. It works best on one instrument playing alone, and the result is a guess, tab most of all, so check it in the editor.',
          })}
        </p>
        <label className="block space-y-1 text-sm font-medium text-app-text">
          {t('tr-file', { defaultValue: 'Audio file' })}
          <input
            type="file"
            accept="audio/*"
            onChange={(e) => void tr.open(e.target.files?.[0])}
            className={FILE_FIELD}
          />
        </label>
        {tr.phase === 'decoding' && (
          <p role="status" className="text-sm text-app-text-muted">
            {t('tr-decoding', { defaultValue: 'Opening the file…' })}
          </p>
        )}
        <p role="alert" className="min-h-6 text-sm text-app-danger">
          {tr.error === 'transcribe-failed'
            ? t('tr-failed', { defaultValue: "Couldn't find the notes on this device. Try a shorter stretch." })
            : tr.error === 'separate-failed'
              ? t('tr-separate-failed', {
                  defaultValue: "Couldn't separate the instruments on this device. Try the whole recording instead.",
                })
              : tr.error}
        </p>

        {tr.duration > 0 && (
          <>
            <div className="grid gap-4 sm:grid-cols-2">
              <label className="block space-y-1 text-sm font-medium text-app-text">
                {t('tr-start', { defaultValue: 'Start at (seconds)' })}
                <input
                  type="number"
                  min={0}
                  max={maxStart}
                  value={tr.start}
                  onChange={(e) => tr.setStart(Math.max(0, Math.min(maxStart, Number(e.target.value) || 0)))}
                  className={FIELD}
                />
              </label>
              <label className="block space-y-1 text-sm font-medium text-app-text">
                {t('tr-length', { defaultValue: 'Length' })}
                <select
                  value={tr.length}
                  onChange={(e) => tr.setLength(Number(e.target.value) as (typeof LENGTHS)[number])}
                  className={FIELD}
                >
                  {LENGTHS.map((n) => (
                    <option key={n} value={n}>
                      {t('tr-seconds', { count: n, defaultValue: '{{count}} seconds' })}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block space-y-1 text-sm font-medium text-app-text">
                {t('new-field-instrument', { defaultValue: 'Instrument' })}
                <select
                  value={tr.instrument}
                  onChange={(e) => tr.setInstrument(e.target.value as (typeof INSTRUMENTS)[number])}
                  className={FIELD}
                >
                  {INSTRUMENTS.map((i) => (
                    <option key={i} value={i}>
                      {instrumentName(t, i)}
                    </option>
                  ))}
                </select>
              </label>
              {tr.canSeparate && (
                <label className="block space-y-1 text-sm font-medium text-app-text sm:col-span-2">
                  {t('tr-source', { defaultValue: 'Listen to' })}
                  <select
                    value={tr.source}
                    onChange={(e) => tr.setSource(e.target.value as Source)}
                    className={FIELD}
                    aria-describedby="tr-source-hint"
                  >
                    <option value="mix">{t('tr-source-mix', { defaultValue: 'The whole recording' })}</option>
                    <option value="other">
                      {t('tr-source-other', { defaultValue: 'Guitar, piano and other instruments' })}
                    </option>
                    <option value="vocals">{t('tr-source-vocals', { defaultValue: 'The voice' })}</option>
                    <option value="bass">{t('tr-source-bass', { defaultValue: 'The bass' })}</option>
                  </select>
                  <span id="tr-source-hint" className="block text-xs font-normal text-app-text-muted">
                    {t('tr-source-hint', {
                      defaultValue:
                        'Picking one pulls it out of the mix first, on your device. The first time it downloads a 180 MB model, and it takes a few minutes for a long stretch.',
                    })}
                  </span>
                </label>
              )}
              <div className="grid grid-cols-2 gap-4">
                <div className="space-y-1">
                  <label className="block space-y-1 text-sm font-medium text-app-text">
                    {t('tr-tempo', { defaultValue: 'Tempo (bpm)' })}
                    <input
                      type="number"
                      min={40}
                      max={240}
                      value={tr.bpm}
                      onChange={(e) => tr.setBpm(Math.max(40, Math.min(240, Number(e.target.value) || 100)))}
                      className={FIELD}
                      aria-describedby="tr-tempo-hint"
                    />
                    <span id="tr-tempo-hint" className="block text-xs font-normal text-app-text-muted">
                      {tr.heardBpm === null
                        ? t('tr-tempo-none', {
                            defaultValue: 'Set it to the tempo you hear. It is found from the notes once they are in.',
                          })
                        : tr.bpmTyped
                          ? t('tr-tempo-typed', {
                              bpm: tr.heardBpm,
                              defaultValue: 'You set this. The recording sounds like {{bpm}} bpm.',
                            })
                          : t('tr-tempo-heard', {
                              defaultValue:
                                'Heard in the recording. Change it if it sounds off, or double or halve it.',
                            })}
                    </span>
                  </label>
                  {tr.bpmTyped && tr.heardBpm !== null && (
                    <button
                      type="button"
                      onClick={tr.useHeardBpm}
                      className="text-xs font-normal text-app-accent underline"
                    >
                      {t('tr-tempo-use-heard', { bpm: tr.heardBpm, defaultValue: 'Use {{bpm}} bpm' })}
                    </button>
                  )}
                </div>
                <label className="block space-y-1 text-sm font-medium text-app-text">
                  {t('tr-beats', { defaultValue: 'Beats per bar' })}
                  <select value={tr.beats} onChange={(e) => tr.setBeats(Number(e.target.value))} className={FIELD}>
                    {[2, 3, 4, 6].map((n) => (
                      <option key={n} value={n}>
                        {n}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-3">
              <button
                type="button"
                disabled={working || tr.phase === 'decoding'}
                onClick={() => void tr.run()}
                className={PRIMARY_BUTTON}
              >
                {t('tr-run', { defaultValue: 'Find the notes' })}
              </button>
              {working && (
                <>
                  <button type="button" onClick={tr.cancel} className={SECONDARY_BUTTON}>
                    {t('tr-cancel', { defaultValue: 'Cancel' })}
                  </button>
                  <progress
                    value={tr.progress}
                    max={1}
                    aria-label={t('tr-progress', { defaultValue: 'Finding the notes' })}
                    className="h-2 w-40"
                  />
                  <span role="status" className="text-sm text-app-text-muted">
                    {tr.stage === 'download'
                      ? t('tr-stage-download', { defaultValue: 'Downloading the model…' })
                      : tr.stage === 'separate'
                        ? t('tr-stage-separate', { defaultValue: 'Separating the instruments…' })
                        : t('tr-stage-notes', { defaultValue: 'Finding the notes…' })}
                  </span>
                </>
              )}
            </div>
          </>
        )}
      </div>

      {tr.draft && (
        <div className="space-y-4 pt-4">
          <p role="status" className="text-sm text-app-text-muted">
            {t('tr-found', {
              count: tr.heardCount,
              defaultValue: 'Found {{count}} notes. Change the tempo or bar length above and the draft follows.',
            })}
          </p>
          <div className="rmm-sheet overflow-x-auto p-2">
            <ScoreRenderer
              doc={tr.draft}
              label={t('tr-draft-alt', { defaultValue: 'The draft score found in the recording' })}
            />
          </div>
          <form onSubmit={(e) => void save(e)} className="rmm-measure space-y-4">
            <label className="block space-y-1 text-sm font-medium text-app-text">
              {t('new-field-title', { defaultValue: 'Title' })}
              <input
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                maxLength={120}
                required
                className={FIELD}
              />
            </label>
            <label className="block space-y-1 text-sm font-medium text-app-text">
              {t('new-field-composer', { defaultValue: 'Composer' })}
              <input value={composer} onChange={(e) => setComposer(e.target.value)} maxLength={120} className={FIELD} />
            </label>
            <p role="alert" className="min-h-6 text-sm text-app-danger">
              {saveError}
            </p>
            <button type="submit" disabled={saving} className={PRIMARY_BUTTON}>
              {t('tr-save', { defaultValue: 'Save and open the editor' })}
            </button>
          </form>
        </div>
      )}
    </Shell>
  );
}
