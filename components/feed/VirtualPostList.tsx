import { useCallback, useEffect, useLayoutEffect, useRef, useState, memo } from'react';
import { useWindowVirtualizer } from'@tanstack/react-virtual';
import type { FeedItem } from'@/lib/feed-types';
import { RMHarkCard } from'./RMHarkCard';
import { focusPost, registerWindowedList } from'./feed-nav';
import { useStableListMotion } from'@/hooks/useStableListMotion';
import { useFlyoverOverscan } from'@/components/flyover/useFlyoverOverscan';
import { emitFlyover } from'@/lib/flyover/bridge';
import type { SurfaceKind } from'@/lib/flyover/types';
import { flyoverRange, rowsChanged } from'./virtual-range';

// useLayoutEffect warns during SSR; use useEffect on the server so the render
// stays quiet, and keep pre-paint timing on the client (scrollMargin must be
// right before the virtualized rows paint). Mirrors FeedList.
const useIsoLayoutEffect = typeof window !=='undefined'? useLayoutEffect : useEffect;

// Estimate before a row is measured. Matches `contain-intrinsic-size`on
// `.feed-card-cv`(globals.css), incl. the floating-card top gutter (§8.3).
const ESTIMATED_ROW_HEIGHT = 332;
const OVERSCAN = 6;

/**
 * A RMHark row memoized on its `item`, so a parent re-render for unrelated
 * reasons (search input, tab flip, live count tick elsewhere) doesn't re-render
 * every card. RMHarkCard's own store/session subscriptions still update it when
 * its data actually changes. Exported for the (small, deeply-nested) lists that
 * keep a plain map instead of full windowing.
 */
export const MemoRMHarkCard = memo(function MemoRMHarkCard({ item }: { item: FeedItem }) {
 return <RMHarkCard item={item} />;
});

interface VirtualPostListProps {
 items: FeedItem[];
 /** Applied to the list container (both the plain and windowed variants). */
 className?: string;
 /** Marks the list as a flyover surface of this kind (`data-flyover-surface`; no style reads it, so Off is unchanged). */
 flyover?: SurfaceKind;
}

/**
 * Windowed list of RMHark cards — the home feed's windowing (FeedList) extracted
 * for the profile/tag/community/bookmarks columns, which previously rendered
 * `items.map(<RMHarkCard/>)`unvirtualized and unmemoized.
 *
 * Like FeedList it virtualizes against WINDOW scroll (the _site shell scrolls the
 * document), tracks its offset from the top of the page as `scrollMargin`, and
 * only mounts the rows in view (+ overscan). Cards are floating glass slabs now
 * (§8.3), so the list floats them over aurora gutters (space-y-3 gaps + px-3 side
 * gutters + pt-3 first-card gap) exactly like the home feed. The caller keeps its
 * headers, empty states, infinite-scroll sentinel, and"load more"controls.
 */
export function VirtualPostList({ items, className, flyover }: VirtualPostListProps) {
 const parentRef = useRef<HTMLDivElement>(null);
 const [scrollMargin, setScrollMargin] = useState(0);
 const enteringIds = useStableListMotion(
 items.map((item) => item.id),
 { maxAnimated: 8 },
 );

 // Server render + first client (hydration) render → a plain list so the SSR
 // HTML has content and hydration matches; `feed-card-cv`skips layout/paint for
 // offscreen cards until the virtualizer takes over on mount.
 const [virtualized, setVirtualized] = useState(false);
 useEffect(() => {
 setVirtualized(true);
 }, []);

 // Flyover (21): while it is active, rows reaching `flyoverOverscan` px above the viewport are mounted too, so the wall
 // behind the reader is never empty. 0 whenever it is off, and then the range is the library's own.
 const flyoverOverscan = useFlyoverOverscan();
 const virtualizerRef = useRef<ReturnType<typeof useWindowVirtualizer> | null>(null);
 const rangeExtractor = useCallback(
 (range: Parameters<typeof flyoverRange>[0]) =>
 flyoverRange(range, flyoverOverscan, virtualizerRef.current?.scrollOffset ?? 0, (i) => {
 const m = virtualizerRef.current?.measurementsCache[i];
 return m ? { start: m.start, end: m.end } : undefined;
 }),
 [flyoverOverscan],
 );

 const virtualizer = useWindowVirtualizer({
 count: items.length,
 estimateSize: () => ESTIMATED_ROW_HEIGHT,
 overscan: OVERSCAN,
 rangeExtractor,
 // Stable per-post key so measured heights survive prepends/reorders.
 getItemKey: (index) => items[index]?.id ?? index,
 scrollMargin,
 });

 virtualizerRef.current = virtualizer;

 useIsoLayoutEffect(() => {
 if (!virtualized) return;
 const el = parentRef.current;
 if (!el || typeof window ==='undefined') return;
 const update = () => {
 const top = el.getBoundingClientRect().top + window.scrollY;
 setScrollMargin((prev) => (Math.abs(prev - top) > 1 ? top : prev));
 };
 update();
 // Content above the list (profile header, tabs, composer) can resize and
 // shift where the list starts — observe the document so scrollMargin follows.
 const ro = new ResizeObserver(update);
 ro.observe(document.body);
 window.addEventListener('resize', update);
 return () => {
 ro.disconnect();
 window.removeEventListener('resize', update);
 };
 }, [virtualized]);

 // Keyboard (feed-nav.tsx): `focusIndex(i)` focuses the post at row i, or scrolls the row into the window and records
 // `pendingFocusId`, which the row's ref callback consumes when it mounts. No timer and no requestAnimationFrame.
 const pendingFocusId = useRef<string | null>(null);
 const live = useRef({ items, virtualized, scrollToIndex: virtualizer.scrollToIndex });
 useEffect(() => {
 live.current = { items, virtualized, scrollToIndex: virtualizer.scrollToIndex };
 });
 useEffect(
 () =>
 registerWindowedList({
 contains: (el) => !!parentRef.current?.contains(el),
 indexOf: (el) => Number(el.closest<HTMLElement>('[data-index]')?.dataset.index ?? -1),
 count: () => live.current.items.length,
 focusIndex: (i) => {
 const id = live.current.items[i]?.id;
 if (!id) return;
 const mounted = parentRef.current?.querySelector<HTMLElement>(`[data-index="${i}"] [data-feed-post]`);
 if (mounted) return focusPost(mounted);
 if (!live.current.virtualized) return;
 pendingFocusId.current = id;
 live.current.scrollToIndex(i, { align:'auto'});
 },
 }),
 [],
 );

 const virtualRows = virtualizer.getVirtualItems();
 const windowed = virtualized && virtualRows.length > 0;
 const rows = windowed
 ? virtualRows.map((row) => ({ index: row.index, key: row.key, start: row.start }))
 : items.map((item, index) => ({ index, key: item.id, start: 0 }));

 // V-8: a row mounting inside this fixed-height box changes no size the engine observes, so while the flyover is
 // active the list says when the mounted rows changed. Off, `flyoverOverscan` is 0 and this does nothing.
 const mountedSignature = rows.map((row) => String(row.key)).join('|');
 const reported = useRef<readonly string[] | null>(null);
 useEffect(() => {
 if (flyoverOverscan <= 0) {
 reported.current = null;
 return;
 }
 const keys = mountedSignature === '' ? [] : mountedSignature.split('|');
 if (!rowsChanged(reported.current, keys)) return;
 reported.current = keys;
 emitFlyover('invalidate');
 }, [flyoverOverscan, mountedSignature]);

 // The row/card structure stays the same across the SSR plain-list → windowed
 // transition. React therefore preserves visible cards instead of remounting
 // them and restarting image, media, or entrance animations after hydration.
 return (
 <div
 ref={parentRef}
 data-flyover-surface={flyover}
 className={`${windowed ? 'relative ' : ''}w-full ${className ?? ''}`.trim()}
 style={windowed ? { height: `${virtualizer.getTotalSize()}px`} : undefined}
 >
 {rows.map((row) => {
 const item = items[row.index];
 if (!item) return null;
 const entering = enteringIds.has(item.id);
 return (
 <div
 key={row.key}
 data-index={row.index}
 ref={
 windowed
 ? pendingFocusId.current === item.id
 ? (el: HTMLDivElement | null) => {
 virtualizer.measureElement(el);
 const post = el?.querySelector<HTMLElement>('[data-feed-post]');
 if (post && pendingFocusId.current === item.id) {
 pendingFocusId.current = null;
 focusPost(post);
 }
 }
 : virtualizer.measureElement
 : undefined
 }
 style={
 windowed
 ? {
 position:'absolute',
 top: 0,
 left: 0,
 width:'100%',
 transform: `translateY(${row.start - virtualizer.options.scrollMargin}px)`,
 }
 : undefined
 }
 >
 <div
 data-fly="row"
 className={`px-3 pt-3 ${!windowed && !entering ?'feed-card-cv':''} ${entering ?'arrive':''}`.trim()}
 >
 <MemoRMHarkCard item={item} />
 </div>
 </div>
 );
 })}
 </div>
 );
}
