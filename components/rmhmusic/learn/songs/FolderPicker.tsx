/**
 * FolderPicker — the library's side panel on "Mine": "All songs" and the member's folders as an outline,
 * each with rename and delete, and a new-folder action. Presentational: the library owns the data and
 * the API calls (it passes `onSelect`, `onCreate`, `onRename`, `onDelete`).
 */
import { Pencil, Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { folderLines } from '@/lib/rmhmusic/songbook/library';
import type { FolderRow } from '@/lib/rmhmusic/songbook/songbook-schema';
import { SECONDARY_BUTTON } from '../buttons';

const ROW = 'flex min-h-11 min-w-0 flex-1 items-center rounded-app-sm px-3 text-start text-sm transition-colors';
const ICON_BUTTON =
  'inline-flex min-h-11 min-w-11 items-center justify-center rounded-app-sm text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text disabled:opacity-50';

export function FolderPicker({
  folders,
  selected,
  busy = false,
  onSelect,
  onCreate,
  onRename,
  onDelete,
}: {
  folders: readonly FolderRow[];
  /** The folder being shown, or null for every song. */
  selected: string | null;
  busy?: boolean;
  onSelect: (id: string | null) => void;
  onCreate: () => void;
  onRename: (folder: FolderRow) => void;
  onDelete: (folder: FolderRow) => void;
}) {
  const { t } = useTranslation('c-rmhmusic');
  const lines = folderLines(folders);
  const pick = (active: boolean) =>
    cn(
      ROW,
      active ? 'bg-app-surface-hover font-semibold text-app-text' : 'text-app-text-muted hover:bg-app-surface-hover',
    );
  return (
    <nav
      aria-label={t('folders-label', {
        defaultValue: 'Folders',
      })}
      className="space-y-2"
    >
      <ul className="space-y-0.5">
        <li>
          <button
            type="button"
            onClick={() => onSelect(null)}
            aria-current={selected === null ? 'true' : undefined}
            className={pick(selected === null)}
          >
            {t('folders-all', {
              defaultValue: 'All songs',
            })}
          </button>
        </li>
        {lines.map((f) => (
          <li key={f.id} className="flex items-center" style={{ paddingInlineStart: `${f.depth * 0.75}rem` }}>
            <button
              type="button"
              onClick={() => onSelect(f.id)}
              aria-current={selected === f.id ? 'true' : undefined}
              className={pick(selected === f.id)}
            >
              <span className="min-w-0 flex-1 truncate">{f.name}</span>
              <span className="ms-2 text-xs text-app-text-muted">{f.songCount}</span>
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => onRename(f)}
              className={ICON_BUTTON}
              aria-label={t('folder-rename', {
                name: f.name,
                defaultValue: 'Rename {{name}}',
              })}
            >
              <Pencil className="h-4 w-4" aria-hidden="true" />
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => onDelete(f)}
              className={ICON_BUTTON}
              aria-label={t('folder-delete', {
                name: f.name,
                defaultValue: 'Delete {{name}}',
              })}
            >
              <Trash2 className="h-4 w-4" aria-hidden="true" />
            </button>
          </li>
        ))}
      </ul>
      <button type="button" disabled={busy} onClick={onCreate} className={`${SECONDARY_BUTTON} w-full`}>
        <Plus className="h-4 w-4" aria-hidden="true" />
        {t('folder-new', {
          defaultValue: 'New folder',
        })}
      </button>
    </nav>
  );
}
