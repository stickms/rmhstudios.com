/* eslint-disable local/no-adhoc-spinner -- in-button busy icon or inline status: <Spinner> renders role="status" and would join the control accessible name */
import { useEffect, useState, useCallback, useRef } from'react';
import { useTranslation } from'react-i18next';
import { Hash, Loader2 } from'lucide-react';
import { VirtualPostList } from'./VirtualPostList';
import { ColumnHeader } from'./ColumnHeader';
import { useArrival } from '@/components/ui/arrive';
import { useFlyoverEnd } from '@/components/flyover/useFlyoverEnd';
import { Button } from'@/components/ui/button';
import { Spinner } from'@/components/ui/spinner';
import { EmptyState } from'@/components/ui/empty-state';
import type { FeedItem } from'@/lib/feed-types';

export function TagColumn({
 tag,
 initialData,
}: {
 tag: string;
 /** First page prefetched by the route loader. */
 initialData?: { items: FeedItem[]; nextCursor: string | null; hasMore: boolean } | null;
}) {
 const { t } = useTranslation('feed');
 // Seed from the loader when provided so the feed paints immediately and the
 // mount fetch is skipped. Pagination still fetches.
 const seeded = useRef(initialData !== undefined && initialData !== null);
 const [items, setItems] = useState<FeedItem[]>(initialData?.items ?? []);
 const [cursor, setCursor] = useState<string | null>(initialData?.nextCursor ?? null);
 const [hasMore, setHasMore] = useState(!!initialData?.hasMore);
 const [loading, setLoading] = useState(!seeded.current);
 const [loadingMore, setLoadingMore] = useState(false);
 // Steel M9: posts fetched here replace the spinner; the loader's first page is there on first paint.
 const arrival = useArrival(!loading);
 // Flyover (21): the root carries the marker in every state (spinner, empty, list); `data-fly-end` says the tag has no
 // more pages, after hydration only.
 const flyEnd = useFlyoverEnd(!loading && !hasMore && items.length > 0);

 const load = useCallback(
 async (cur?: string) => {
 try {
 const url = new URL(`/api/tags/${encodeURIComponent(tag)}`, window.location.origin);
 if (cur) url.searchParams.set('cursor', cur);
 const res = await fetch(url.toString(), { credentials:'include'});
 if (!res.ok) return;
 const data = await res.json();
 setItems((prev) => (cur ? [...prev, ...data.items] : data.items));
 setCursor(data.nextCursor ?? null);
 setHasMore(!!data.hasMore);
 } finally {
 setLoading(false);
 }
 },
 [tag],
 );

 useEffect(() => {
 // First mount already has the loader's first page; consume the seed and skip
 // the fetch. Subsequent tag navigations fall through and fetch client-side.
 if (seeded.current) {
 seeded.current = false;
 setLoading(false);
 return;
 }
 setLoading(true);
 load();
 }, [load]);

 const loadMore = async () => {
 if (!cursor) return;
 setLoadingMore(true);
 await load(cursor);
 setLoadingMore(false);
 };

 return (
 <div data-flyover-surface="discovery" data-fly-end={flyEnd}>
 <ColumnHeader icon={Hash} title={tag} />

 {loading && (
 <div className="flex justify-center px-4 pt-4 pb-12">
 <Spinner />
 </div>
 )}
 {!loading &&
 (items.length === 0 ? (
 <EmptyState
 className={arrival}
 description={t('no-posts-with-tag', {
 tag,
 defaultValue:'No posts with #{{tag}} yet.',
 })}
 />
 ) : (
 <VirtualPostList items={items} className={arrival} />
 ))}

 {hasMore && (
 <div className="flex justify-center px-4 pt-4 pb-12">
 <Button variant="default"size="sm"onClick={loadMore} disabled={loadingMore}>
 {loadingMore ? (
 <Loader2 className="h-4 w-4 animate-spin"/>
 ) : (
 t('load-more', { defaultValue:'Load more'})
 )}
 </Button>
 </div>
 )}
 </div>
 );
}
