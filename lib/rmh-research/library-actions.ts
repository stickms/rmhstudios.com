/** The saved library's writes and its export link, kept out of `.tsx` files (`useeffect-fetch-ratchet`). */
import { api, apiUrl } from '@/lib/contract/client';
import type { BodyOf } from '@/lib/contract/endpoint';
import type { CiteFormat } from './cite';
import {
  libraryExportApi,
  libraryRemoveApi,
  librarySaveApi,
  libraryUpdateApi,
  type ReadStatus,
} from './library.contract';

/** Save a paper by any address it is known by; the answer carries its saved address (`item.workId`). */
export const saveWork = (id: string) => api(librarySaveApi, { body: { id } });

/** Change a saved paper's tags, note, status or last page; send only what changes. */
export const updateSaved = (patch: BodyOf<typeof libraryUpdateApi>) => api(libraryUpdateApi, { body: patch });

export const removeSaved = (id: string) => api(libraryRemoveApi, { query: { id } });

export interface LibraryExportFilters {
  tag?: string | undefined;
  status?: ReadStatus | undefined;
  /** Saved addresses (`item.workId`), at most `LIBRARY_LIMITS.exportIds`. */
  ids?: readonly string[] | undefined;
}

/** The export's URL, for an `<a href download>` or a `fetch`: the route answers with the file itself. */
export function libraryExportUrl(format: CiteFormat, filters: LibraryExportFilters = {}): string {
  return apiUrl(libraryExportApi, {
    query: {
      format,
      ...(filters.tag ? { tag: filters.tag } : {}),
      ...(filters.status ? { status: filters.status } : {}),
      ...(filters.ids?.length ? { ids: filters.ids.join(',') } : {}),
    },
  });
}
