/**
 * EditorToolbar — every control the keyboard has, as buttons (so a phone can write too), plus the score's
 * settings. From `lg` it is the page's side panel (sticky), on a phone it sits under the score.
 *
 * Groups: what to write (duration, dot, rest, tie, accidental, octave), what to change (delete, undo,
 * redo, measures), tab entry (string and fret) when the tab shows, a chord symbol, the score's settings
 * (key, time, tempo, what shows) and the save status. Every control is a native element.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { keyOfFifths } from '@/lib/rmhmusic/score/melody';
import type { EditorAction, EditorState } from '@/lib/rmhmusic/score/editor';
import type { Duration, ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { SECONDARY_BUTTON } from '@/components/rmhmusic/learn/buttons';
import { durationName } from './editor-text';
import type { SaveStatus } from './useScoreAutosave';

const TOOL =
  'inline-flex min-h-11 min-w-11 items-center justify-center rounded-app-sm border border-app-border px-2 text-sm text-app-text transition-colors hover:bg-app-surface-hover disabled:opacity-50 aria-pressed:bg-app-surface-hover aria-pressed:font-semibold';
const FIELD =
  'min-h-11 w-full rounded-app-sm border border-app-border bg-app-surface px-3 text-sm text-app-text placeholder:text-app-text-muted';
const GROUP = 'space-y-2';
const HEADING = 'text-xs font-semibold tracking-wide text-app-text-muted uppercase';

/** The length buttons: a plain fraction, and the key that sets it (Sibelius-style: 1 is the shortest, 7 the whole). */
const DURATIONS: { dur: Duration; label: string; key: string }[] = [
  { dur: 'w', label: '1', key: '7' },
  { dur: 'h', label: '1/2', key: '6' },
  { dur: 'q', label: '1/4', key: '5' },
  { dur: '8', label: '1/8', key: '4' },
  { dur: '16', label: '1/16', key: '3' },
  { dur: '32', label: '1/32', key: '2' },
  { dur: '64', label: '1/64', key: '1' },
];

export function EditorToolbar({
  state,
  doc,
  canUndo,
  canRedo,
  status,
  dispatch,
  onSaveNow,
}: {
  state: EditorState;
  doc: ScoreDoc;
  canUndo: boolean;
  canRedo: boolean;
  status: SaveStatus;
  dispatch: (a: EditorAction) => void;
  onSaveNow: () => void;
}) {
  const { t } = useTranslation('c-rmhmusic');
  const [fretString, setFretString] = useState(1);
  const [fret, setFret] = useState('0');
  const [chord, setChord] = useState('');
  const showsTab = doc.meta.display !== 'staff';
  const strings = doc.meta.tuning.length;

  return (
    <div className="space-y-5">
      <section className={GROUP} aria-labelledby="rmm-ed-write">
        <h2 id="rmm-ed-write" className={HEADING}>
          {t('ed-write', { defaultValue: 'Write' })}
        </h2>
        <div
          className="flex flex-wrap gap-1"
          role="group"
          aria-label={t('ed-duration', { defaultValue: 'Note length' })}
        >
          {DURATIONS.map((d) => (
            <button
              key={d.dur}
              type="button"
              aria-pressed={state.duration === d.dur}
              aria-label={durationName(t, d.dur)}
              title={`${durationName(t, d.dur)} (${d.key})`}
              onClick={() => dispatch({ type: 'setDuration', dur: d.dur })}
              className={TOOL}
            >
              <span aria-hidden="true">{d.label}</span>
            </button>
          ))}
        </div>
        <div className="flex flex-wrap gap-1">
          <button
            type="button"
            aria-pressed={state.dots > 0}
            onClick={() => dispatch({ type: 'toggleDot' })}
            className={TOOL}
          >
            {t('ed-dot', { defaultValue: 'Dot' })}
          </button>
          <button type="button" onClick={() => dispatch({ type: 'insertRest' })} className={TOOL}>
            {t('ed-rest', { defaultValue: 'Rest' })}
          </button>
          <button type="button" onClick={() => dispatch({ type: 'toggleTie' })} className={TOOL}>
            {t('ed-tie', { defaultValue: 'Tie' })}
          </button>
          <button
            type="button"
            aria-pressed={state.accidental === 1}
            aria-label={t('ed-sharp', { defaultValue: 'Sharp' })}
            onClick={() => dispatch({ type: 'setAccidental', alter: 1 })}
            className={TOOL}
          >
            ♯
          </button>
          <button
            type="button"
            aria-pressed={state.accidental === -1}
            aria-label={t('ed-flat', { defaultValue: 'Flat' })}
            onClick={() => dispatch({ type: 'setAccidental', alter: -1 })}
            className={TOOL}
          >
            ♭
          </button>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          <button
            type="button"
            onClick={() => dispatch({ type: 'shiftOctave', by: -1 })}
            className={TOOL}
            aria-label={t('ed-octave-down', { defaultValue: 'Octave down' })}
          >
            −
          </button>
          <span className="min-w-24 text-center text-sm text-app-text-muted">
            {t('ed-octave', { octave: state.octave, defaultValue: 'Octave {{octave}}' })}
          </span>
          <button
            type="button"
            onClick={() => dispatch({ type: 'shiftOctave', by: 1 })}
            className={TOOL}
            aria-label={t('ed-octave-up', { defaultValue: 'Octave up' })}
          >
            +
          </button>
        </div>
        <p className="text-xs leading-5 text-app-text-muted">
          {t('ed-keys-hint', {
            defaultValue:
              'Keys: A to G write a note, 1 to 7 set its length, R a rest, T a tie, arrows move or change pitch, Backspace deletes.',
          })}
        </p>
      </section>

      <section className={GROUP} aria-labelledby="rmm-ed-edit">
        <h2 id="rmm-ed-edit" className={HEADING}>
          {t('ed-edit', { defaultValue: 'Edit' })}
        </h2>
        <div className="flex flex-wrap gap-1">
          <button type="button" disabled={!canUndo} onClick={() => dispatch({ type: 'undo' })} className={TOOL}>
            {t('ed-undo', { defaultValue: 'Undo' })}
          </button>
          <button type="button" disabled={!canRedo} onClick={() => dispatch({ type: 'redo' })} className={TOOL}>
            {t('ed-redo', { defaultValue: 'Redo' })}
          </button>
          <button type="button" onClick={() => dispatch({ type: 'deleteEvent' })} className={TOOL}>
            {t('ed-delete', { defaultValue: 'Delete' })}
          </button>
          <button type="button" onClick={() => dispatch({ type: 'addMeasure' })} className={TOOL}>
            {t('ed-add-measure', { defaultValue: 'Add measure' })}
          </button>
          <button
            type="button"
            disabled={doc.measures.length <= 1}
            onClick={() => dispatch({ type: 'deleteMeasure' })}
            className={TOOL}
          >
            {t('ed-delete-measure', { defaultValue: 'Delete measure' })}
          </button>
        </div>
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            dispatch({ type: 'addChord', symbol: chord });
          }}
        >
          <input
            value={chord}
            onChange={(e) => setChord(e.target.value)}
            maxLength={16}
            className={FIELD}
            aria-label={t('ed-chord', { defaultValue: 'Chord symbol on the selected note' })}
            placeholder={t('ed-chord-placeholder', { defaultValue: 'Chord, e.g. Am7' })}
          />
          <button type="submit" className={SECONDARY_BUTTON}>
            {t('ed-chord-set', { defaultValue: 'Set' })}
          </button>
        </form>
      </section>

      {showsTab && (
        <section className={GROUP} aria-labelledby="rmm-ed-tab">
          <h2 id="rmm-ed-tab" className={HEADING}>
            {t('ed-tab', { defaultValue: 'Tab' })}
          </h2>
          <form
            className="flex items-end gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              dispatch({ type: 'setFret', string: fretString, fret: Number.parseInt(fret, 10) });
            }}
          >
            <label className="block flex-1 text-xs text-app-text-muted">
              {t('ed-string', { defaultValue: 'String' })}
              <select value={fretString} onChange={(e) => setFretString(Number(e.target.value))} className={FIELD}>
                {Array.from({ length: strings }, (_, i) => i + 1).map((s) => (
                  <option key={s} value={s}>
                    {s}
                  </option>
                ))}
              </select>
            </label>
            <label className="block flex-1 text-xs text-app-text-muted">
              {t('ed-fret', { defaultValue: 'Fret' })}
              <input
                type="number"
                min={0}
                max={30}
                inputMode="numeric"
                value={fret}
                onChange={(e) => setFret(e.target.value)}
                className={FIELD}
              />
            </label>
            <button type="submit" className={SECONDARY_BUTTON}>
              {t('ed-fret-set', { defaultValue: 'Write' })}
            </button>
          </form>
        </section>
      )}

      <section className={GROUP} aria-labelledby="rmm-ed-score">
        <h2 id="rmm-ed-score" className={HEADING}>
          {t('ed-score', { defaultValue: 'Score' })}
        </h2>
        <div className="grid grid-cols-2 gap-2">
          <label className="block text-xs text-app-text-muted">
            {t('ed-key', { defaultValue: 'Key' })}
            <select
              value={doc.meta.fifths}
              onChange={(e) => dispatch({ type: 'setMeta', patch: { fifths: Number(e.target.value) } })}
              className={FIELD}
            >
              {Array.from({ length: 15 }, (_, i) => i - 7).map((f) => (
                <option key={f} value={f}>
                  {t('ed-key-major', { key: keyOfFifths(f), defaultValue: '{{key}} major' })}
                </option>
              ))}
            </select>
          </label>
          <label className="block text-xs text-app-text-muted">
            {t('ed-display', { defaultValue: 'Show' })}
            <select
              value={doc.meta.display}
              onChange={(e) =>
                dispatch({ type: 'setMeta', patch: { display: e.target.value as ScoreDoc['meta']['display'] } })
              }
              className={FIELD}
            >
              <option value="staff">{t('ed-display-staff', { defaultValue: 'Staff' })}</option>
              <option value="tab">{t('ed-display-tab', { defaultValue: 'Tab' })}</option>
              <option value="both">{t('ed-display-both', { defaultValue: 'Staff and tab' })}</option>
            </select>
          </label>
          <label className="block text-xs text-app-text-muted">
            {t('ed-beats', { defaultValue: 'Beats per bar' })}
            <input
              type="number"
              min={1}
              max={16}
              value={doc.meta.beats}
              onChange={(e) => {
                const n = Number.parseInt(e.target.value, 10);
                if (n >= 1 && n <= 16) dispatch({ type: 'setMeta', patch: { beats: n } });
              }}
              className={FIELD}
            />
          </label>
          <label className="block text-xs text-app-text-muted">
            {t('ed-beat-type', { defaultValue: 'Beat unit' })}
            <select
              value={doc.meta.beatType}
              onChange={(e) =>
                dispatch({ type: 'setMeta', patch: { beatType: Number(e.target.value) as 2 | 4 | 8 | 16 } })
              }
              className={FIELD}
            >
              {[2, 4, 8, 16].map((b) => (
                <option key={b} value={b}>
                  {b}
                </option>
              ))}
            </select>
          </label>
          <label className="block text-xs text-app-text-muted">
            {t('ed-bpm', { defaultValue: 'Tempo' })}
            <input
              type="number"
              min={20}
              max={300}
              value={doc.meta.bpm}
              onChange={(e) => {
                const n = Number.parseInt(e.target.value, 10);
                if (n >= 20 && n <= 300) dispatch({ type: 'setMeta', patch: { bpm: n } });
              }}
              className={FIELD}
            />
          </label>
          <label className="block text-xs text-app-text-muted">
            {t('ed-capo', { defaultValue: 'Capo' })}
            <input
              type="number"
              min={0}
              max={12}
              value={doc.meta.capo}
              onChange={(e) => {
                const n = Number.parseInt(e.target.value, 10);
                if (n >= 0 && n <= 12) dispatch({ type: 'setMeta', patch: { capo: n } });
              }}
              className={FIELD}
            />
          </label>
        </div>
      </section>

      <section className={GROUP} aria-labelledby="rmm-ed-save">
        <h2 id="rmm-ed-save" className={HEADING}>
          {t('ed-save', { defaultValue: 'Saving' })}
        </h2>
        <p role="status" className="text-sm text-app-text-muted">
          {status === 'saved'
            ? t('ed-status-saved', { defaultValue: 'All changes saved.' })
            : status === 'saving'
              ? t('ed-status-saving', { defaultValue: 'Saving…' })
              : status === 'failed'
                ? t('ed-status-failed', { defaultValue: "Couldn't save. Your changes are still here; try again." })
                : t('ed-status-unsaved', { defaultValue: 'Unsaved changes. They save a few seconds after you stop.' })}
        </p>
        <button
          type="button"
          disabled={status === 'saved' || status === 'saving'}
          onClick={onSaveNow}
          className={SECONDARY_BUTTON}
        >
          {t('ed-save-now', { defaultValue: 'Save now' })}
        </button>
      </section>
    </div>
  );
}
