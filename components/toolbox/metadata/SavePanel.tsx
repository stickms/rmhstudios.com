import { useId } from 'react';
import { Redo2, Save, Undo2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Label } from '@/components/ui/label';
import { Notice } from '@/components/ui/rules';
import { Select } from '@/components/ui/select';
import { ToolSection } from '@/components/toolbox/ToolFrame';
import { safeFileName } from '@/lib/shared/download';
import { failureLabel } from './copy';
import { COVER_LIMITS, type EditorSettings, type SaveAs } from './save';
import type { Metadata, Problem } from './use-metadata';

const ID3: ReadonlySet<string> = new Set(['mp3', 'aac', 'wav', 'aiff']);

/** Files that something went wrong with, each with why. */
export function Problems({ list, title }: { list: readonly Problem[]; title: string }) {
  const { t } = useTranslation('toolbox');
  if (!list.length) return null;
  return (
    <Notice tone="danger">
      <p className="t-body">{title}</p>
      <ul>
        {list.map((p, i) => (
          <li key={i} className="t-meta break-words">
            <bdi>{p.name}</bdi> {failureLabel(t, p.reason)}
          </li>
        ))}
      </ul>
    </Notice>
  );
}

/** How the files are saved. Only the choices that these files have. */
export function SaveSettings({ m }: { m: Metadata }) {
  const { t } = useTranslation('toolbox');
  const ids = { as: useId(), cover: useId(), id3: useId(), id3v1: useId() };
  const files = [...m.files.values()];
  const { settings, setSettings } = m;
  const inPlace = files.some((f) => f.handle);
  const id3 = files.some((f) => ID3.has(f.format.id));
  const mp3 = files.some((f) => f.format.id === 'mp3' || f.format.id === 'aac');
  const covers = files.some((f) => f.format.pictures !== 'none');
  const archives = files.some((f) => f.from);
  const loose = files.filter((f) => !f.handle).length;
  const saveAs: SaveAs = settings.saveAs === 'original' && !inPlace ? 'zip' : settings.saveAs;
  const limit = (px: number) => (px ? t('md-cover-limit-px', { defaultValue: '{{px}} pixels', px }) : t('md-cover-limit-none', { defaultValue: 'As large as it is' }));

  return (
    <ToolSection title={t('md-saving', { defaultValue: 'Saving' })}>
      <div className="grid gap-4 sm:grid-cols-2">
        {(files.length > 1 || inPlace) && (
          <div className="flex flex-col gap-2">
            <Label htmlFor={ids.as}>{t('md-save-as', { defaultValue: 'Save as' })}</Label>
            <Select id={ids.as} value={saveAs} onChange={(e) => setSettings({ saveAs: e.target.value as SaveAs })}>
              <option value="zip">{t('md-save-zip', { defaultValue: 'New copies, several in a ZIP' })}</option>
              <option value="separate">{t('md-save-separate', { defaultValue: 'New copies, one by one' })}</option>
              {inPlace && <option value="original">{t('md-save-original', { defaultValue: 'Over the original files' })}</option>}
            </Select>
            {archives && saveAs !== 'separate' && (
              <p className="t-meta">{t('md-save-archive', { defaultValue: 'An archive you opened comes back whole, as a ZIP.' })}</p>
            )}
            {saveAs === 'original' && (
              <p className="t-meta">
                {loose
                  ? t('md-save-original-loose', { count: loose, defaultValue_one: 'The browser cannot write to {{count}} of them, so that one is downloaded.', defaultValue_other: 'The browser cannot write to {{count}} of them, so those are downloaded.' })
                  : t('md-save-original-hint', { defaultValue: 'The old metadata is replaced for good. File names stay as they are.' })}
              </p>
            )}
          </div>
        )}
        {covers && (
          <div className="flex flex-col gap-2">
            <Label htmlFor={ids.cover}>{t('md-cover-limit', { defaultValue: 'Largest side of a new cover' })}</Label>
            <Select id={ids.cover} value={String(settings.coverLimit)} onChange={(e) => setSettings({ coverLimit: Number(e.target.value) })}>
              {COVER_LIMITS.map((px) => (
                <option key={px} value={px}>
                  {limit(px)}
                </option>
              ))}
            </Select>
          </div>
        )}
        {id3 && (
          <div className="flex flex-col gap-2">
            <Label htmlFor={ids.id3}>{t('md-id3', { defaultValue: 'ID3 version' })}</Label>
            <Select id={ids.id3} value={settings.id3} onChange={(e) => setSettings({ id3: e.target.value as EditorSettings['id3'] })}>
              <option value="keep">{t('md-id3-keep', { defaultValue: 'The one each file has' })}</option>
              <option value="2.3">{t('md-id3-23', { defaultValue: 'ID3v2.3, read by older players' })}</option>
              <option value="2.4">{t('md-id3-24', { defaultValue: 'ID3v2.4' })}</option>
            </Select>
          </div>
        )}
        {mp3 && (
          <div className="flex flex-col gap-2">
            <Label htmlFor={ids.id3v1}>{t('md-id3v1', { defaultValue: 'Old ID3v1 tag' })}</Label>
            <Select id={ids.id3v1} value={settings.id3v1} onChange={(e) => setSettings({ id3v1: e.target.value as EditorSettings['id3v1'] })}>
              <option value="keep">{t('md-id3v1-keep', { defaultValue: 'Update it where there is one' })}</option>
              <option value="always">{t('md-id3v1-always', { defaultValue: 'Write it to every file' })}</option>
              <option value="never">{t('md-id3v1-never', { defaultValue: 'Remove it' })}</option>
            </Select>
          </div>
        )}
      </div>
    </ToolSection>
  );
}

/** Undo, how much has changed, and Save, in reach however long the list is. */
export function SaveBar({ m }: { m: Metadata }) {
  const { t } = useTranslation('toolbox');
  const count = m.changed.size;
  const total = m.files.size;
  const save = () => {
    const album = m.doc.groups.filter((g) => g.files.some((id) => m.changed.has(id)));
    const name = album.length === 1 && album[0]!.family === 'audio' ? (m.doc.drafts[album[0]!.files[0]!]?.tags.fields.album ?? '') : '';
    void m.save(`${safeFileName(name, 'files')}.zip`);
  };
  const status = m.saving
    ? t('md-save-progress', { defaultValue: 'Saving {{done}} of {{total}}', done: m.saving.done, total: m.saving.total })
    : m.report && m.report.saved > 0
      ? m.report.how === 'original'
        ? t('md-saved-original', { count: m.report.saved, defaultValue_one: '{{count}} file saved in place', defaultValue_other: '{{count}} files saved in place' })
        : t('md-saved-copies', { count: m.report.saved, defaultValue_one: '{{count}} file saved', defaultValue_other: '{{count}} files saved' })
      : count
        ? t('md-changed', { defaultValue: '{{changed}} of {{total}} changed', changed: count, total })
        : t('md-no-changes', { defaultValue: 'No changes yet' });
  return (
    <div role="toolbar" aria-label={t('md-save-bar', { defaultValue: 'Undo and save' })} className="flex min-h-14 items-center gap-2 border-t border-site-border bg-site-bg py-2 site-sticky-pinned lg:sticky" style={{ bottom: 0, zIndex: 10 }}>
      <IconButton icon={Undo2} label={t('md-undo', { defaultValue: 'Undo' })} disabled={!m.canUndo} onClick={m.undo} />
      <IconButton icon={Redo2} label={t('md-redo', { defaultValue: 'Redo' })} disabled={!m.canRedo} onClick={m.redo} />
      <span className="t-meta min-w-0 flex-1" role="status">
        {status}
      </span>
      <Button variant="primary" disabled={!count} loading={m.saving !== null} onClick={save}>
        <Save aria-hidden />
        {t('md-save', { defaultValue: 'Save' })}
      </Button>
    </div>
  );
}
