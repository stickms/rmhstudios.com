/**
 * How files get in: dropped (folders too), chosen, or a whole folder opened. Archives are opened in `archives.ts`. Where the browser gives a handle to the
 * file itself (Chromium), it is kept, so the edited file can be saved over the original when asked.
 */

import type { ArchiveFile } from '@/lib/toolbox/metadata/archive';

export interface Picked {
  file: File;
  /** The folder it sat in, with `/` between levels. Empty when that is not known. */
  folder: string;
  handle?: FileSystemFileHandle;
  /** The opened or dropped folder. Asking to write to it covers every file in it. */
  root?: FileSystemDirectoryHandle;
  /** The archive it was unpacked from, and its place there. */
  from?: { archive: Archive; entry: ArchiveFile };
}

export interface Archive {
  /** Its file name with no extension. */
  name: string;
  /** Everything in it, editable or not. */
  files: readonly ArchiveFile[];
}

type PermissionHandle = { requestPermission?: (o: { mode: 'readwrite' }) => Promise<PermissionState> };
type PickerWindow = {
  showOpenFilePicker?: (o: { multiple: boolean }) => Promise<FileSystemFileHandle[]>;
  showDirectoryPicker?: (o: { mode: 'readwrite'; id: string }) => Promise<FileSystemDirectoryHandle>;
};
const picker = (): PickerWindow => (typeof window === 'undefined' ? {} : (window as unknown as PickerWindow));

export const canPickFiles = (): boolean => typeof picker().showOpenFilePicker === 'function';
export const canOpenFolder = (): boolean => typeof picker().showDirectoryPicker === 'function';

/** Files a system leaves in folders, which nobody means to edit. */
export const isJunk = (name: string): boolean => name.startsWith('.') || /^(thumbs\.db|desktop\.ini)$/i.test(name);
const MOST = 5000;

async function walkHandle(dir: FileSystemDirectoryHandle, root: FileSystemDirectoryHandle, path: string, out: Picked[]): Promise<void> {
  for await (const entry of (dir as unknown as { values(): AsyncIterable<FileSystemFileHandle | FileSystemDirectoryHandle> }).values()) {
    if (out.length >= MOST || isJunk(entry.name)) continue;
    if (entry.kind === 'directory') await walkHandle(entry as FileSystemDirectoryHandle, root, `${path}/${entry.name}`, out);
    else out.push({ file: await (entry as FileSystemFileHandle).getFile(), folder: path, handle: entry as FileSystemFileHandle, root });
  }
}

async function walkEntry(entry: FileSystemEntry, path: string, out: Picked[]): Promise<void> {
  if (out.length >= MOST || isJunk(entry.name)) return;
  if (entry.isFile) {
    const file = await new Promise<File>((resolve, reject) => (entry as FileSystemFileEntry).file(resolve, reject));
    out.push({ file, folder: path });
    return;
  }
  const reader = (entry as FileSystemDirectoryEntry).createReader();
  const inside = path ? `${path}/${entry.name}` : entry.name;
  // A folder is read a hundred names at a time, until a read comes back empty.
  for (;;) {
    const some = await new Promise<FileSystemEntry[]>((resolve, reject) => reader.readEntries(resolve, reject));
    if (!some.length) return;
    for (const e of some) await walkEntry(e, inside, out);
  }
}

/** The file or folder itself, where the browser gives one. Without it the drop is still read, but not saved in place. */
async function handleOf(item: DataTransferItem): Promise<FileSystemHandle | null> {
  try {
    return (await (item as { getAsFileSystemHandle?: () => Promise<FileSystemHandle | null> }).getAsFileSystemHandle?.()) ?? null;
  } catch {
    return null;
  }
}

/** Every file in a drop, folders opened. What the drop holds must be asked for before the first wait. */
export async function filesFromDrop(data: DataTransfer): Promise<Picked[]> {
  const items = Array.from(data.items ?? []).filter((i) => i.kind === 'file');
  const plain = Array.from(data.files);
  const taken = items.map((item) => ({
    handle: handleOf(item),
    entry: item.webkitGetAsEntry?.() ?? null,
    file: item.getAsFile(),
  }));
  const out: Picked[] = [];
  for (const { handle, entry, file } of taken) {
    const h = await handle;
    if (h?.kind === 'directory') await walkHandle(h as FileSystemDirectoryHandle, h as FileSystemDirectoryHandle, h.name, out);
    else if (h) out.push({ file: await (h as FileSystemFileHandle).getFile(), folder: '', handle: h as FileSystemFileHandle });
    else if (entry) await walkEntry(entry, '', out);
    else if (file) out.push({ file, folder: '' });
  }
  return out.length ? out : plain.map((file) => ({ file, folder: '' }));
}

const isCancelled = (e: unknown): boolean => e instanceof DOMException && e.name === 'AbortError';

/** The system's file picker, with handles. Null when it was closed. */
export async function pickFiles(): Promise<Picked[] | null> {
  try {
    const handles = await picker().showOpenFilePicker!({ multiple: true });
    return await Promise.all(handles.map(async (handle) => ({ file: await handle.getFile(), folder: '', handle })));
  } catch (e) {
    if (isCancelled(e)) return null;
    throw e;
  }
}

export async function openFolder(): Promise<Picked[] | null> {
  try {
    const root = await picker().showDirectoryPicker!({ mode: 'readwrite', id: 'metadata' });
    const out: Picked[] = [];
    await walkHandle(root, root, root.name, out);
    return out;
  } catch (e) {
    if (isCancelled(e)) return null;
    throw e;
  }
}

/** Whether the file may be written to, asking when that is not settled. Must start from a click. */
export async function mayWrite(p: Pick<Picked, 'handle' | 'root'>): Promise<boolean> {
  const target = (p.root ?? p.handle) as PermissionHandle | undefined;
  if (!target) return false;
  if (!target.requestPermission) return true;
  try {
    return (await target.requestPermission({ mode: 'readwrite' })) === 'granted';
  } catch {
    return false;
  }
}

/** Replace a file's content. The browser writes beside it and swaps at the end, so a failure leaves the original. */
export async function writeOver(handle: FileSystemFileHandle, data: Blob): Promise<File> {
  const out = await handle.createWritable();
  try {
    await out.write(data);
  } catch (e) {
    try {
      await out.abort();
    } catch {
      // Closed by the failure already. The failure itself is what to tell.
    }
    throw e;
  }
  await out.close();
  return handle.getFile();
}
