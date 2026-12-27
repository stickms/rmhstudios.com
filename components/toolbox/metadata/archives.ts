import { archiveKind, archiveStem, openZip, type ArchiveFile } from '@/lib/toolbox/metadata/archive';
import { blobSource } from '@/lib/toolbox/metadata/bytes';
import { MetadataError } from '@/lib/toolbox/metadata/types';
import { isJunk, type Picked } from './intake';
import type { FromUnpacker } from './unpack.worker';

const WITH_WORDS = /\.(txt|nfo|cue|m3u8?|log|html?|xml|json|csv|svg|wav|aiff?|bmp|tiff?|docx?|psd)$/i;

function unpackInWorker(file: File): Promise<ArchiveFile[]> {
  const worker = new Worker(new URL('./unpack.worker.ts', import.meta.url), { type: 'module', name: 'metadata-unpack' });
  const out: ArchiveFile[] = [];
  return new Promise<ArchiveFile[]>((resolve, reject) => {
    worker.onmessage = ({ data: m }: MessageEvent<FromUnpacker>) => {
      if ('done' in m) resolve(out);
      else if ('failed' in m) reject(m.failed === 'unknown' ? new Error('unpack') : new MetadataError(m.failed));
      else out.push({ path: m.path, data: new Blob([m.data]), modified: file.lastModified, packs: WITH_WORDS.test(m.path) });
    };
    worker.onerror = () => reject(new Error('unpack worker'));
    worker.postMessage(file);
  }).finally(() => worker.terminate());
}

/**
 * The files in an archive, each as if it had been picked from a folder with the archive's name. Null when it is not an
 * archive. The rest of what the archive holds stays with it, so it can be saved whole again.
 */
export async function openArchive({ file, folder }: Picked): Promise<Picked[] | null> {
  const kind = await archiveKind(blobSource(file), file.name);
  if (!kind) return null;
  let files: ArchiveFile[];
  try {
    files = await (kind === 'zip'
      ? openZip(file).catch((e: unknown) => {
          // ZIP64 and the rarer kinds of compression are left to libarchive.
          if (e instanceof MetadataError && e.reason === 'layout') return unpackInWorker(file);
          throw e;
        })
      : unpackInWorker(file));
  } catch (e) {
    if (e instanceof MetadataError && (e.reason === 'layout' || e.reason === 'too-large')) throw new MetadataError('archive', e.message);
    throw e;
  }
  const archive = { name: archiveStem(file.name), files };
  return files.flatMap((entry) => {
    const parts = entry.path.split('/');
    if (parts.some(isJunk) || parts[0] === '__MACOSX') return [];
    const name = parts.pop()!;
    return [{ file: new File([entry.data], name, { lastModified: entry.modified }), folder: [folder, archive.name, ...parts].filter(Boolean).join('/'), from: { archive, entry } }];
  });
}
