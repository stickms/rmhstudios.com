/**
 * ImportScreen — `/rmhmusic/songs/import`: turn a photo, scan or PDF of sheet music or tab into a song. The member
 * picks a file; each page is read on request (one of their monthly pages), shown as the parsed notation beside the
 * original, and can be corrected with a note ("this is guitar tab", "bar 12 is wrong") or approved. Approved pages
 * become one private song and the editor opens on it. The upload is never stored: only the approved score is.
 */
import { useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ScoreRenderer } from '@/components/rmhmusic/score/ScoreRenderer';
import { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';
import { PRIMARY_BUTTON, SECONDARY_BUTTON } from '../learn/buttons';
import { Shell } from '../learn/LessonScreen';
import { instrumentName } from '../learn/songs/SongGrid';
import { useSheetImport, type PageError, type PageState } from './useSheetImport';

const FIELD =
  'min-h-11 w-full rounded-app-sm border border-app-border bg-app-surface px-3 text-sm text-app-text placeholder:text-app-text-muted';
// The button sits 6px from the field's edge on every side; `px-3` from FIELD would push it further from the left.
const FILE_FIELD = `${FIELD.replace(' px-3', '')} file:mr-3 file:cursor-pointer file:rounded-app-sm file:border-0 file:bg-app-accent file:h-7 file:px-3 file:text-sm file:font-medium file:text-app-accent-fg p-1.5`;

export function ImportScreen() {
  const { t } = useTranslation('c-rmhmusic');
  const navigate = useNavigate();
  const imp = useSheetImport();
  const [title, setTitle] = useState('');
  const [composer, setComposer] = useState('');
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState('');
  const approved = imp.pages.filter((p) => p.approved).length;
  const left = imp.quota?.left;

  const limitText = t('imp-err-limit', {
    defaultValue: "You've used this month's pages. They renew next month, or upgrade for more.",
  });
  const errorText = (e: PageError) =>
    e === 'limit'
      ? limitText
      : e === 'file'
        ? t('imp-err-file', { defaultValue: "That page couldn't be prepared. Try a clearer or smaller file." })
        : t('imp-err-unavailable', { defaultValue: "Couldn't read that page. Try again, or try a clearer picture." });

  async function save(e: React.FormEvent) {
    e.preventDefault();
    if (title.trim() === '') {
      setSaveError(t('new-title-required', { defaultValue: 'Give the song a title.' }));
      return;
    }
    setSaving(true);
    setSaveError('');
    try {
      const r = await imp.save({ title: title.trim(), composer: composer.trim(), tags: [] });
      if (r) await navigate({ to: '/rmhmusic/songs/$songId/edit', params: { songId: r.id } });
    } catch {
      setSaveError(t('new-failed', { defaultValue: "Couldn't make the song. Try again." }));
      setSaving(false);
    }
  }

  return (
    <Shell
      title={t('imp-title', { defaultValue: 'Import sheet music' })}
      wide
      back={{ to: '/rmhmusic/songs', label: t('song-back', { defaultValue: 'All songs' }) }}
    >
      <div className="rmm-measure space-y-4">
        <p className="text-sm leading-6 text-app-text-muted">
          {t('imp-intro', {
            defaultValue:
              'Choose a photo, scan or PDF of one part. Each page is read for you to check; only the score you approve is saved, never the picture. Tab from a picture is a best guess, so check it.',
          })}
        </p>
        <label className="block space-y-1 text-sm font-medium text-app-text">
          {t('new-field-instrument', { defaultValue: 'Instrument' })}
          <select
            value={imp.instrument}
            onChange={(e) => imp.setInstrument(e.target.value as (typeof INSTRUMENTS)[number])}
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
          {t('imp-file', { defaultValue: 'PDF or picture' })}
          <input
            type="file"
            accept="application/pdf,image/png,image/jpeg,image/webp"
            onChange={(e) => void imp.open(e.target.files?.[0])}
            className={FILE_FIELD}
          />
        </label>
        <p role="alert" className="min-h-6 text-sm text-app-danger">
          {imp.fileError}
        </p>
        {imp.quota && (
          <p role="status" className="text-sm text-app-text-muted">
            {left === null || left === undefined
              ? t('imp-unlimited', { defaultValue: 'No page limit for your account.' })
              : left === 0
                ? limitText
                : t('imp-left', {
                    left,
                    limit: imp.quota.limit ?? 0,
                    defaultValue: '{{left}} of {{limit}} pages left this month.',
                  })}
          </p>
        )}
      </div>

      {imp.pages.map((p, i) => (
        <PageCard
          key={i}
          index={i}
          page={p}
          canRead={left === null || left === undefined || left > 0}
          error={p.error ? errorText(p.error) : ''}
          onRead={(note) => void imp.read(i, note, p)}
          onApprove={(v) => imp.approve(i, v)}
        />
      ))}

      {approved > 0 && (
        <form onSubmit={(e) => void save(e)} className="rmm-measure space-y-4 pt-4">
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
            {t('imp-save', {
              count: approved,
              defaultValue: 'Save {{count}} approved pages and open the editor',
              defaultValue_one: 'Save the approved page and open the editor',
            })}
          </button>
        </form>
      )}
    </Shell>
  );
}

function PageCard({
  index,
  page,
  canRead,
  error,
  onRead,
  onApprove,
}: {
  index: number;
  page: PageState;
  canRead: boolean;
  error: string;
  onRead: (note?: string) => void;
  onApprove: (v: boolean) => void;
}) {
  const { t } = useTranslation('c-rmhmusic');
  const [note, setNote] = useState('');
  const reading = page.status === 'reading';
  return (
    <section
      aria-label={t('imp-page', { n: index + 1, defaultValue: 'Page {{n}}' })}
      className="space-y-3 border-t border-app-border pt-4"
    >
      <h2 className="text-sm font-semibold text-app-text">
        {t('imp-page', { n: index + 1, defaultValue: 'Page {{n}}' })}
      </h2>
      {page.status === 'idle' || page.status === 'error' ? (
        <div className="space-y-2">
          <button type="button" disabled={!canRead} onClick={() => onRead()} className={SECONDARY_BUTTON}>
            {t('imp-read', { defaultValue: 'Read this page' })}
          </button>
          <p role="alert" className="min-h-6 text-sm text-app-danger">
            {error}
          </p>
        </div>
      ) : null}
      {reading && (
        <p role="status" className="text-sm text-app-text-muted">
          {t('imp-reading', { defaultValue: 'Reading the page…' })}
        </p>
      )}
      {page.status === 'ready' && page.doc && page.image && (
        <div className="space-y-3">
          <div className="grid gap-4 lg:grid-cols-2">
            <div>
              <p className="mb-1 text-xs font-medium text-app-text-muted">
                {t('imp-original', { defaultValue: 'Your page' })}
              </p>
              <img
                src={page.image.preview}
                alt={t('imp-original-alt', { n: index + 1, defaultValue: 'Page {{n}} as you chose it' })}
                className="w-full rounded-app-sm border border-app-border bg-white"
              />
            </div>
            <div>
              <p className="mb-1 text-xs font-medium text-app-text-muted">
                {t('imp-result', { defaultValue: 'What was read' })}
              </p>
              <div className="rmm-sheet overflow-x-auto p-2">
                <ScoreRenderer
                  doc={page.doc}
                  label={t('imp-result-alt', { n: index + 1, defaultValue: 'The music read from page {{n}}' })}
                />
              </div>
            </div>
          </div>
          {page.warnings.length > 0 && (
            <ul className="list-disc ps-5 text-sm text-app-text-muted">
              {page.warnings.map((w, k) => (
                <li key={k}>{w}</li>
              ))}
            </ul>
          )}
          <div className="flex flex-wrap items-end gap-3">
            <button
              type="button"
              onClick={() => onApprove(!page.approved)}
              className={page.approved ? SECONDARY_BUTTON : PRIMARY_BUTTON}
            >
              {page.approved
                ? t('imp-unapprove', { defaultValue: 'Approved (undo)' })
                : t('imp-approve', { defaultValue: 'Approve this page' })}
            </button>
            <label className="min-w-48 flex-1 space-y-1 text-sm font-medium text-app-text">
              {t('imp-note', { defaultValue: 'Something wrong? Say what' })}
              <input
                value={note}
                onChange={(e) => setNote(e.target.value)}
                maxLength={300}
                placeholder={t('imp-note-ph', { defaultValue: 'e.g. this is guitar tab, or bar 12 is wrong' })}
                className={FIELD}
              />
            </label>
            <button
              type="button"
              disabled={!canRead || note.trim() === ''}
              onClick={() => onRead(note.trim())}
              className={SECONDARY_BUTTON}
            >
              {t('imp-change', { defaultValue: 'Read again' })}
            </button>
          </div>
          <p role="alert" className="min-h-6 text-sm text-app-danger">
            {error}
          </p>
        </div>
      )}
    </section>
  );
}
