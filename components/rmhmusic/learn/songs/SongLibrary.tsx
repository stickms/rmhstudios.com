/**
 * SongLibrary — `/rmhmusic/songs`: the member's songs ("Mine") and everyone's public songs ("Public").
 *
 * - **Mine** has a folder side panel (from `lg`; under the songs on a phone), a card grid, and per-song
 *   actions: make public or private (public needs the member's attestation that they may share it),
 *   add to or remove from a folder, delete. Folders are made, renamed and deleted from the panel.
 * - **Public** searches by title, composer or tag (the box waits 250 ms after the last key) and can be
 *   narrowed by instrument. Public songs are for playing along, not copying.
 * - Both pages load more with a cursor. Songs show the learner's bests (the play-along's record).
 */
import { useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus } from 'lucide-react';
import { api } from '@/lib/contract/client';
import { useDebouncedCallback } from '@/hooks/useDebouncedCallback';
import { toast } from '@/lib/toast';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { usePrompt } from '@/components/ui/prompt-dialog';
import { Tabs } from '@/components/ui/tabs';
import { createApiSongSaver, type SongBest } from '@/lib/rmhmusic/learn/songs/saver';
import { searchText } from '@/lib/rmhmusic/songbook/library';
import {
  addToFolderApi,
  createFolderApi,
  deleteFolderApi,
  deleteSongApi,
  listFoldersApi,
  listMySongsApi,
  removeFromFolderApi,
  renameFolderApi,
  searchSongsApi,
  updateSongApi,
} from '@/lib/rmhmusic/songbook/songbook.contract';
import { INSTRUMENTS, type FolderRow, type SongSummary } from '@/lib/rmhmusic/songbook/songbook-schema';
import { PRIMARY_BUTTON, SECONDARY_BUTTON } from '../buttons';
import { Shell } from '../LessonScreen';
import { useInputRelease } from '../useLearnInput';
import { FolderPicker } from './FolderPicker';
import { instrumentName, SongGrid } from './SongGrid';

type T = ReturnType<typeof useTranslation>['t'];
type Tab = 'mine' | 'public';

const SMALL_BUTTON =
  'inline-flex min-h-11 items-center rounded-app-sm px-2 text-sm font-medium text-app-accent transition-colors hover:bg-app-surface-hover disabled:opacity-50';
const FIELD =
  'min-h-11 w-full rounded-app-sm border border-app-border bg-app-surface px-3 text-sm text-app-text placeholder:text-app-text-muted';

export function SongLibrary() {
  const { t } = useTranslation('c-rmhmusic');
  const queryClient = useQueryClient();
  const confirm = useConfirm();
  const prompt = usePrompt();
  const saver = useMemo(() => createApiSongSaver(), []);
  useInputRelease();

  const [tab, setTab] = useState<Tab>('mine');
  const [folder, setFolder] = useState<string | null>(null);
  const [typed, setTyped] = useState('');
  const [q, setQ] = useState<string | undefined>(undefined);
  const [instrument, setInstrument] = useState<(typeof INSTRUMENTS)[number] | ''>('');
  const [working, setWorking] = useState(false);
  const setQSoon = useDebouncedCallback((raw: string) => setQ(searchText(raw)), 250);

  const bestsQuery = useQuery({
    queryKey: ['rmhmusic', 'songs', 'bests'],
    queryFn: () => saver.bests(),
    retry: false,
  });
  const bests: readonly SongBest[] = bestsQuery.data ?? [];

  const folders = useQuery({
    queryKey: ['rmhmusic', 'songbook', 'folders'],
    queryFn: ({ signal }) => api(listFoldersApi, { signal }),
    retry: false,
  });
  const mine = useInfiniteQuery({
    queryKey: ['rmhmusic', 'songbook', 'mine', folder],
    queryFn: ({ pageParam, signal }) =>
      api(listMySongsApi, {
        query: { ...(folder ? { folderId: folder } : {}), ...(pageParam ? { cursor: pageParam } : {}) },
        signal,
      }),
    initialPageParam: '',
    getNextPageParam: (last) => last.nextCursor ?? undefined,
    retry: false,
    enabled: tab === 'mine',
  });
  const pub = useInfiniteQuery({
    queryKey: ['rmhmusic', 'songbook', 'public', q ?? '', instrument],
    queryFn: ({ pageParam, signal }) =>
      api(searchSongsApi, {
        query: {
          ...(q ? { q } : {}),
          ...(instrument ? { instrument } : {}),
          ...(pageParam ? { cursor: pageParam } : {}),
        },
        signal,
      }),
    initialPageParam: '',
    getNextPageParam: (last) => last.nextCursor ?? undefined,
    retry: false,
    enabled: tab === 'public',
  });

  /** Run one change, then refresh everything the songbook shows; a failure says so and changes nothing. */
  async function change(run: () => Promise<unknown>, failed: string, done?: string) {
    setWorking(true);
    try {
      await run();
      await queryClient.invalidateQueries({ queryKey: ['rmhmusic', 'songbook'] });
      if (done) toast.success(done);
    } catch {
      toast.error(failed);
    } finally {
      setWorking(false);
    }
  }

  const folderList: FolderRow[] = folders.data?.folders ?? [];
  const active = tab === 'mine' ? mine : pub;
  const songs = active.data?.pages.flatMap((p) => p.songs) ?? [];

  async function newFolder() {
    const name = await prompt({
      title: t('folder-new-title', { defaultValue: 'New folder' }),
      label: t('folder-name-label', { defaultValue: 'Folder name' }),
      confirmLabel: t('folder-create', { defaultValue: 'Create' }),
      validate: (v) =>
        v.trim() === '' ? t('folder-name-required', { defaultValue: 'Give the folder a name.' }) : null,
    });
    if (name === null) return;
    await change(
      () => api(createFolderApi, { body: { name: name.trim(), parentId: folder } }),
      t('folder-create-failed', { defaultValue: "Couldn't make the folder." }),
    );
  }

  async function renameFolder(f: FolderRow) {
    const name = await prompt({
      title: t('folder-rename-title', { defaultValue: 'Rename folder' }),
      label: t('folder-name-label', { defaultValue: 'Folder name' }),
      initialValue: f.name,
      confirmLabel: t('folder-rename-confirm', { defaultValue: 'Rename' }),
      validate: (v) =>
        v.trim() === '' ? t('folder-name-required', { defaultValue: 'Give the folder a name.' }) : null,
    });
    if (name === null || name.trim() === f.name) return;
    await change(
      () => api(renameFolderApi, { params: { id: f.id }, body: { name: name.trim() } }),
      t('folder-rename-failed', { defaultValue: "Couldn't rename the folder." }),
    );
  }

  async function deleteFolder(f: FolderRow) {
    const ok = await confirm({
      title: t('folder-delete-title', { name: f.name, defaultValue: 'Delete {{name}}?' }),
      description: t('folder-delete-body', { defaultValue: 'The songs in it stay in your library.' }),
      confirmLabel: t('folder-delete-confirm', { defaultValue: 'Delete folder' }),
      danger: true,
    });
    if (!ok) return;
    await change(
      () => api(deleteFolderApi, { params: { id: f.id } }),
      t('folder-delete-failed', { defaultValue: "Couldn't delete the folder." }),
    );
    if (folder === f.id) setFolder(null);
  }

  async function setVisibility(song: SongSummary) {
    if (song.visibility === 'public') {
      await change(
        () => api(updateSongApi, { params: { id: song.id }, body: { visibility: 'private' } }),
        t('song-private-failed', { defaultValue: "Couldn't make the song private." }),
      );
      return;
    }
    const ok = await confirm({
      title: t('song-public-title', { defaultValue: 'Make this song public?' }),
      description: t('song-public-body', {
        defaultValue:
          'Anyone signed in to RMH Music can find it and play along. Only make it public if you wrote it, it is in the public domain, or you have permission to share it.',
      }),
      confirmLabel: t('song-public-confirm', { defaultValue: 'I may share it: make public' }),
    });
    if (!ok) return;
    await change(
      () => api(updateSongApi, { params: { id: song.id }, body: { visibility: 'public', attested: true } }),
      t('song-public-failed', { defaultValue: "Couldn't make the song public." }),
    );
  }

  async function deleteSong(song: SongSummary) {
    const ok = await confirm({
      title: t('song-delete-title', { title: song.title, defaultValue: 'Delete {{title}}?' }),
      description: t('song-delete-body', { defaultValue: 'This removes the song and your scores for it.' }),
      confirmLabel: t('song-delete-confirm', { defaultValue: 'Delete song' }),
      danger: true,
    });
    if (!ok) return;
    await change(
      () => api(deleteSongApi, { params: { id: song.id } }),
      t('song-delete-failed', { defaultValue: "Couldn't delete the song." }),
    );
  }

  const tabs = [
    { id: 'mine', label: t('tab-mine', { defaultValue: 'Mine' }) },
    { id: 'public', label: t('tab-public', { defaultValue: 'Public' }) },
  ];

  const aside =
    tab === 'mine' ? (
      <FolderPicker
        folders={folderList}
        selected={folder}
        busy={working}
        onSelect={setFolder}
        onCreate={() => void newFolder()}
        onRename={(f) => void renameFolder(f)}
        onDelete={(f) => void deleteFolder(f)}
      />
    ) : (
      <div className="space-y-2">
        <label className="block text-sm font-medium text-app-text" htmlFor="rmm-lib-instrument">
          {t('filter-instrument', { defaultValue: 'Instrument' })}
        </label>
        <select
          id="rmm-lib-instrument"
          className={FIELD}
          value={instrument}
          onChange={(e) => setInstrument(e.target.value as (typeof INSTRUMENTS)[number] | '')}
        >
          <option value="">{t('filter-any', { defaultValue: 'Any instrument' })}</option>
          {INSTRUMENTS.map((i) => (
            <option key={i} value={i}>
              {instrumentName(t, i)}
            </option>
          ))}
        </select>
      </div>
    );

  return (
    <Shell
      title={t('songs-title', { defaultValue: 'Songs' })}
      busy={active.isPending}
      aside={aside}
      action={
        <div className="flex flex-wrap gap-2">
          <Link to="/rmhmusic/songs/import" className={SECONDARY_BUTTON}>
            {t('song-import', { defaultValue: 'Import sheet music' })}
          </Link>
          <Link to="/rmhmusic/songs/transcribe" className={SECONDARY_BUTTON}>
            {t('song-transcribe', { defaultValue: 'Transcribe a recording' })}
          </Link>
          <Link to="/rmhmusic/songs/new" className={PRIMARY_BUTTON}>
            <Plus className="h-4 w-4" aria-hidden="true" />
            {t('song-new', { defaultValue: 'New song' })}
          </Link>
        </div>
      }
    >
      <p className="rmm-measure text-sm leading-6 text-app-text-muted">
        {t('songs-intro', {
          defaultValue: 'Read a melody from its score and play it: the cursor can wait for you, or keep time.',
        })}
      </p>
      <Tabs
        tabs={tabs}
        value={tab}
        onChange={(id) => setTab(id === 'public' ? 'public' : 'mine')}
        aria-label={t('songs-tabs', { defaultValue: 'Song library' })}
      />
      {tab === 'public' && (
        <input
          type="search"
          value={typed}
          onChange={(e) => {
            setTyped(e.target.value);
            setQSoon(e.target.value);
          }}
          placeholder={t('search-placeholder', { defaultValue: 'Search by title, composer or tag' })}
          aria-label={t('search-label', { defaultValue: 'Search public songs' })}
          maxLength={80}
          className={`${FIELD} lg:max-w-md`}
        />
      )}
      <SongGrid
        songs={songs}
        pending={active.isPending && !active.isError}
        withActions={tab === 'mine'}
        empty={
          active.isError
            ? t('songs-load-failed', { defaultValue: "Couldn't load your songs." })
            : active.isPending
              ? ''
              : emptyText(t, tab, folder !== null, q !== undefined || instrument !== '')
        }
        note={(song) => (bestsQuery.isPending ? '' : bestsSentence(t, song, bests))}
        actions={
          tab === 'mine'
            ? (song) => (
                <MineActions
                  song={song}
                  folders={folderList}
                  inFolder={folder}
                  busy={working}
                  onVisibility={() => void setVisibility(song)}
                  onDelete={() => void deleteSong(song)}
                  onAdd={(id) =>
                    void change(
                      () => api(addToFolderApi, { params: { id, songId: song.id } }),
                      t('song-folder-failed', { defaultValue: "Couldn't change the folder." }),
                    )
                  }
                  onRemove={(id) =>
                    void change(
                      () => api(removeFromFolderApi, { params: { id, songId: song.id } }),
                      t('song-folder-failed', { defaultValue: "Couldn't change the folder." }),
                    )
                  }
                />
              )
            : undefined
        }
      />
      {active.hasNextPage && (
        <button
          type="button"
          disabled={active.isFetchingNextPage}
          onClick={() => void active.fetchNextPage()}
          className={SECONDARY_BUTTON}
        >
          {t('songs-more', { defaultValue: 'Show more' })}
        </button>
      )}
      <p role="status" className="min-h-6 text-sm leading-6 text-app-text-muted">
        {bestsQuery.isError ? t('songs-bests-failed', { defaultValue: "Couldn't load your best scores." }) : ''}
      </p>
    </Shell>
  );
}

function MineActions({
  song,
  folders,
  inFolder,
  busy,
  onVisibility,
  onDelete,
  onAdd,
  onRemove,
}: {
  song: SongSummary;
  folders: readonly FolderRow[];
  inFolder: string | null;
  busy: boolean;
  onVisibility: () => void;
  onDelete: () => void;
  onAdd: (folderId: string) => void;
  onRemove: (folderId: string) => void;
}) {
  const { t } = useTranslation('c-rmhmusic');
  return (
    <>
      <button type="button" disabled={busy} onClick={onVisibility} className={SMALL_BUTTON}>
        {song.visibility === 'public'
          ? t('song-make-private', { defaultValue: 'Make private' })
          : t('song-make-public', { defaultValue: 'Make public' })}
      </button>
      {inFolder !== null && (
        <button type="button" disabled={busy} onClick={() => onRemove(inFolder)} className={SMALL_BUTTON}>
          {t('song-remove-from-folder', { defaultValue: 'Remove from folder' })}
        </button>
      )}
      {folders.length > 0 && (
        <select
          aria-label={t('song-add-to-folder', { defaultValue: 'Add to folder' })}
          disabled={busy}
          value=""
          onChange={(e) => e.target.value && onAdd(e.target.value)}
          className="min-h-11 max-w-40 rounded-app-sm bg-transparent px-2 text-sm text-app-accent"
        >
          <option value="">{t('song-add-to-folder', { defaultValue: 'Add to folder' })}</option>
          {folders.map((f) => (
            <option key={f.id} value={f.id}>
              {f.name}
            </option>
          ))}
        </select>
      )}
      <button type="button" disabled={busy} onClick={onDelete} className={`${SMALL_BUTTON} ms-auto`}>
        {t('song-delete', { defaultValue: 'Delete' })}
      </button>
    </>
  );
}

function emptyText(t: T, tab: Tab, inFolder: boolean, searching: boolean): React.ReactNode {
  if (tab === 'public')
    return searching
      ? t('public-no-results', { defaultValue: 'No public songs match that search.' })
      : t('public-empty', { defaultValue: 'No public songs yet.' });
  if (inFolder) return t('folder-empty', { defaultValue: 'This folder has no songs yet. Add one from All songs.' });
  return (
    <>
      <p>{t('songs-empty', { defaultValue: 'You have no songs yet.' })}</p>
      <p>{t('songs-empty-hint', { defaultValue: 'Start a new song, then keep it private or share it.' })}</p>
    </>
  );
}

function bestsSentence(t: T, song: SongSummary, bests: readonly SongBest[]): string {
  const wait = bests.find((b) => b.songId === song.id && b.mode === 'wait')?.bestScore;
  const play = bests.find((b) => b.songId === song.id && b.mode === 'play')?.bestScore;
  if (wait === undefined && play === undefined) return t('songs-row-new', { defaultValue: 'Not played yet.' });
  if (play === undefined) return t('songs-row-best-wait', { wait, defaultValue: 'Wait for me: best {{wait}}.' });
  if (wait === undefined) return t('songs-row-best-play', { play, defaultValue: 'Play along: best {{play}}.' });
  return t('songs-row-best-both', {
    wait,
    play,
    defaultValue: 'Wait for me: best {{wait}}. Play along: best {{play}}.',
  });
}
