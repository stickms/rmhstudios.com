/**
 * The notices on the member's saved papers. Kept outside `LIBRARY_KEY`: editing a tag or a note does not change what
 * Crossref says, and the route is limited to 6 asks a minute. Asked once the list has drawn (`enabled`). Its own
 * module, so only the library page's notices load it.
 */
import { queryOptions } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { libraryNoticesApi } from './library-notices.contract';

export const libraryNoticesQueryOptions = (enabled: boolean) =>
  queryOptions({
    queryKey: ['rr', 'library-notices'] as const,
    queryFn: ({ signal }) => api(libraryNoticesApi, { signal }),
    staleTime: 10 * 60_000,
    retry: false,
    enabled,
  });
