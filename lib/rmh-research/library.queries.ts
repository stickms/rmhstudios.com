/**
 * React Query options for the saved library. On the server, `contractQuery` runs the same handler in-process, so a
 * route loader can seed the library page with no second round trip. Every key starts with `LIBRARY_KEY`, so one
 * `invalidateQueries({ queryKey: LIBRARY_KEY })` after a save, change or removal refreshes every view of it.
 */
import { infiniteQueryOptions } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import type { QueryOf } from '@/lib/contract/endpoint';
import { contractQuery } from '@/lib/route/route-query';
import { libraryItemApi, libraryListApi } from './library.contract';

export const LIBRARY_KEY = ['rr', 'library'] as const;

/** The list's filters and sort: everything in its query but the cursor. */
export type LibraryFilters = Omit<QueryOf<typeof libraryListApi>, 'cursor'>;

/** Only the filters that are set, so `?tag=` never goes out empty and equal filters make equal keys. */
function setFilters(f: LibraryFilters): LibraryFilters {
  return {
    ...(f.q ? { q: f.q } : {}),
    ...(f.tag ? { tag: f.tag } : {}),
    ...(f.status ? { status: f.status } : {}),
    ...(f.field ? { field: f.field } : {}),
    ...(f.sort ? { sort: f.sort } : {}),
    ...(f.limit ? { limit: f.limit } : {}),
  };
}

const filterKey = (f: LibraryFilters) => [f.q ?? '', f.tag ?? '', f.status ?? '', f.field ?? 0, f.sort ?? '', f.limit ?? 0] as const;

/** One page of the list; the first when `cursor` is left out. */
export const libraryPageQueryOptions = (filters: LibraryFilters, cursor?: string) =>
  contractQuery(
    [...LIBRARY_KEY, 'page', ...filterKey(filters), cursor ?? ''],
    libraryListApi,
    { query: { ...setFilters(filters), ...(cursor ? { cursor } : {}) } },
    { staleTime: 0 },
  );

/** The list as an infinite query: changing a filter or the sort starts again from the first page. */
export const libraryInfiniteQueryOptions = (filters: LibraryFilters) =>
  infiniteQueryOptions({
    queryKey: [...LIBRARY_KEY, 'list', ...filterKey(filters)] as const,
    queryFn: ({ pageParam, signal }) =>
      api(libraryListApi, { query: { ...setFilters(filters), ...(pageParam ? { cursor: pageParam } : {}) }, signal }),
    initialPageParam: null as string | null,
    getNextPageParam: (page) => page.nextCursor ?? undefined,
    staleTime: 0,
  });

/**
 * Whether one paper is saved, and its state. Pass the `Work`'s own `id`. Turn `enabled` off for a visitor without
 * an account: the route answers them 401.
 */
export const savedItemQueryOptions = (workId: string, enabled = true) =>
  contractQuery([...LIBRARY_KEY, 'item', workId], libraryItemApi, { query: { id: workId }, retries: 0 }, { staleTime: 30_000, enabled });
