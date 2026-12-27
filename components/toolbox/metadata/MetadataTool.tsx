import { useCallback, useEffect, useState } from 'react';
import { FolderOpen } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { RefusedNotice } from '@/components/toolbox/convert/ui/QueueControls';
import { FileDrop } from '@/components/toolbox/convert/ui/FileDrop';
import { ToolFrame } from '@/components/toolbox/ToolFrame';
import { toast } from '@/lib/toast';
import { ACCEPT } from '@/lib/toolbox/metadata/fields';
import { FileGroup } from './FileGroup';
import { canOpenFolder, canPickFiles, filesFromDrop, openFolder, pickFiles, type Picked } from './intake';
import { Problems, SaveBar, SaveSettings } from './SavePanel';
import { useMetadata } from './use-metadata';

/**
 * The metadata editor: tags, covers, dates, places and numbers, in music, video, pictures, books, comics and documents.
 * Files are read and written here in the page. Music opens as albums, so an edit at the top of one reaches every track.
 */
export function MetadataTool() {
  const { t } = useTranslation('toolbox');
  const m = useMetadata();
  const confirm = useConfirm();
  // The server cannot know what this browser can do, so the folder button comes after the first paint.
  const [folders, setFolders] = useState(false);
  useEffect(() => setFolders(canOpenFolder()), []);
  const { add, undo, redo } = m;
  const some = m.files.size > 0;

  const take = useCallback(
    (picked: Promise<Picked[] | null>) => {
      picked.then((files) => files && add(files)).catch(() => toast.error(t('md-open-failed', { defaultValue: 'The files could not be opened. Try choosing them again.' })));
    },
    [add, t],
  );

  const clear = async () => {
    const sure =
      !m.unsaved ||
      (await confirm({
        title: t('md-clear-title', { defaultValue: 'Clear the list?' }),
        description: t('md-clear-body', { defaultValue: 'Changes you have not saved are lost. The files themselves stay as they are.' }),
        confirmLabel: t('md-clear', { defaultValue: 'Clear the list' }),
        danger: true,
      }));
    if (sure) m.clear();
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.key.toLowerCase() !== 'z') return;
      if ((e.target as HTMLElement | null)?.closest('[role="dialog"]')) return;
      e.preventDefault();
      if (e.shiftKey) redo();
      else undo();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [undo, redo]);

  return (
    <ToolFrame slug="metadata">
      <FileDrop
        accept={ACCEPT}
        label={t('md-drop-label', { defaultValue: 'Choose files, or a ZIP of an album' })}
        hint={t('md-drop-hint', { defaultValue: 'MP3, FLAC, M4A, OGG, WAV, MP4, MKV, JPEG, PNG, HEIC, EPUB, CBZ, PDF, Word and more. ZIP, 7z, RAR and TAR open as folders. They stay on this device.' })}
        buttonLabel={t('md-choose', { defaultValue: 'Choose files' })}
        addLabel={t('md-add', { defaultValue: 'Add files' })}
        compact={some}
        onFiles={(files) => void add(files.map((file) => ({ file, folder: '' })))}
        onDropData={(data) => take(filesFromDrop(data))}
        onChoose={() => {
          if (!canPickFiles()) return false;
          take(pickFiles());
          return true;
        }}
      />
      {(some || folders) && (
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
          {folders && (
            <Button variant="ghost" onClick={() => take(openFolder())}>
              <FolderOpen aria-hidden />
              {t('md-open-folder', { defaultValue: 'Open a folder' })}
            </Button>
          )}
          {some && (
            <Button variant="ghost" onClick={() => void clear()}>
              {t('md-clear', { defaultValue: 'Clear the list' })}
            </Button>
          )}
        </div>
      )}
      {m.reading > 0 && (
        <p className="t-meta" role="status">
          {t('md-reading', { count: m.reading, defaultValue_one: 'Reading {{count}} file', defaultValue_other: 'Reading {{count}} files' })}
        </p>
      )}
      <RefusedNotice names={m.refused} message={t('md-refused', { defaultValue: 'These kinds of file are not supported.' })} />
      <Problems list={m.problems} title={t('md-could-not-open', { defaultValue: 'Some files could not be opened.' })} />

      {m.doc.groups.map((g) => (
        <FileGroup key={g.id} group={g} m={m} />
      ))}

      {some && (
        <>
          <SaveSettings m={m} />
          {m.report && <Problems list={m.report.failed} title={t('md-could-not-save', { defaultValue: 'Some files could not be saved.' })} />}
          <SaveBar m={m} />
        </>
      )}
    </ToolFrame>
  );
}
