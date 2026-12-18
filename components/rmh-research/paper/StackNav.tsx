/**
 * The sheet's place in its stack, and the way to its neighbours (loaded lazily by sheet-chrome.tsx, so the room's
 * content and its queries stay out of the layout's entry). `part="head"` is "Previous", "3 of 11" and "Next" in the
 * head; `part="foot"` is the next and previous sheets named by their titles, in the foot. Both are plain links, so the
 * turn to a neighbour is never the only way, and both work with or without the scene.
 *
 * The stack is read from the room's content (`useSiloContent`), which holds the wall's lists. The wall repeats the
 * last question, field or researcher the room was told about; with no room running nothing tells it, so this reads
 * them from the address as well and the stack of a result list is there either way.
 */
import { useMemo } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { parseResearchSearch } from '@/lib/rmh-research/params';
import { roomRouteFor } from '../silo/room-routes';
import { RoomContext, useRoom, type RoomEcho } from '../silo/RoomHost';
import { useSiloContent } from '../silo/silo-content';
import { herePath, placeAmong, type StackEntry, type StackItem, type StackPlace } from './stack';

export type StackPart = 'head' | 'foot';

/** The sheet's place in its stack, or null (a deep link, a sheet in no stack, or the lists not yet loaded). */
export function useStack(): StackPlace | null {
  const content = useSiloContent({ quiet: true });
  const here = useRouterState({
    select: (s) => {
      const search = parseResearchSearch({ ...(s.location.search as Record<string, unknown>) });
      return { path: s.location.pathname, q: search.q?.trim() || null, routeId: s.matches.at(-1)?.routeId };
    },
  });
  return useMemo(() => {
    const row = roomRouteFor(here.routeId);
    return placeAmong(content.entries as readonly (readonly StackEntry[])[], herePath(here.path, here.q), row.sectionIndex);
  }, [content.entries, here.path, here.q, here.routeId]);
}

function Neighbour({ item, word, className }: { item: StackItem; word: string; className?: string }) {
  return (
    <Link
      className={className}
      to={item.to as never}
      params={item.params as never}
      search={item.search as never}
      aria-label={`${word}: ${item.title}`}
    >
      {word}
    </Link>
  );
}

function Inner({ part }: { part: StackPart }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const place = useStack();
  if (!place || place.count < 2) return null;
  if (part === 'head') {
    const num = new Intl.NumberFormat(i18n.language);
    return (
      <nav className="pp-head-place" aria-label={t('pp-stack', { defaultValue: 'Place in its stack' })}>
        {place.prev ? <Neighbour item={place.prev} word={t('pp-previous', { defaultValue: 'Previous' })} /> : <span className="pp-head-place-off" />}
        <span className="pp-head-count">{t('pp-place', { defaultValue: '{{index}} of {{count}}', index: num.format(place.index), count: num.format(place.count) })}</span>
        {place.next ? <Neighbour item={place.next} word={t('pp-next', { defaultValue: 'Next' })} /> : <span className="pp-head-place-off" />}
      </nav>
    );
  }
  return (
    <>
      {place.next ? (
        <span className="pp-foot-next">
          <span>{t('pp-next', { defaultValue: 'Next' })}</span>
          <Link to={place.next.to as never} params={place.next.params as never} search={place.next.search as never}>
            <bdi dir="auto">{place.next.title}</bdi>
          </Link>
        </span>
      ) : null}
      {place.prev ? (
        <span className="pp-foot-next">
          <span>{t('pp-previous', { defaultValue: 'Previous' })}</span>
          <Link to={place.prev.to as never} params={place.prev.params as never} search={place.prev.search as never}>
            <bdi dir="auto">{place.prev.title}</bdi>
          </Link>
        </span>
      ) : null}
    </>
  );
}

export default function StackNav({ part }: { part: StackPart }) {
  const room = useRoom();
  // What the wall repeats, taken from the address when the room has not been told (it is not running, or it is behind).
  const here = useRouterState({
    select: (s) => {
      const m = s.matches.at(-1);
      return { row: roomRouteFor(m?.routeId), params: (m?.params ?? {}) as Record<string, unknown>, search: s.location.search as Record<string, unknown> };
    },
  });
  const search = JSON.stringify(here.search);
  const params = JSON.stringify(here.params);
  const echo = useMemo<RoomEcho>(() => {
    const p = JSON.parse(params) as Record<string, unknown>;
    const parsed = parseResearchSearch({ ...(JSON.parse(search) as Record<string, unknown>) });
    const q = parsed.q?.trim();
    return {
      search: here.row.wall === 'results' && q ? { ...parsed, q } : room.echo.search,
      field: here.row.wall === 'papers' && typeof p.fieldId === 'string' ? p.fieldId : room.echo.field,
      author: here.row.wall === 'works' && typeof p.authorId === 'string' ? p.authorId : room.echo.author,
    };
  }, [params, search, here.row, room.echo]);
  const value = useMemo(() => ({ ...room, echo }), [room, echo]);
  return (
    <RoomContext.Provider value={value}>
      <Inner part={part} />
    </RoomContext.Provider>
  );
}
