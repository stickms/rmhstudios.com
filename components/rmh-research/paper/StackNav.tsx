/**
 * The sheet's place among its neighbours, and the way to them (loaded lazily by sheet-chrome.tsx, so the room's content
 * stays out of the layout's entry). `part="head"` is "Previous", "3 of 11" and "Next" in the head; `part="foot"` is the
 * next and previous sheets named by their titles, in the foot; `part="from"` is the head's first word, the place the
 * sheet was taken from, which falls back to `fallback` (the lobby) when there is none. All are plain links, so the turn to a neighbour is never
 * the only way, and both work with or without the scene.
 *
 * The stack is the leaves of the place the sheet was opened from, as the wall hung them: the last place a list page
 * published in full (`room.stack`, silo/RoomHost.tsx). A sheet opened by its address has no place behind it and shows
 * nothing. A neighbour is followed as the wall follows a sheet, so the trip is the room's.
 */
import type { ReactNode } from 'react';
import { useRouter, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useRoom } from '../silo/RoomHost';
import { herePath, stackOf, type StackItem, type StackPlace } from './stack';

export type StackPart = 'head' | 'foot' | 'from';

/** The sheet's place among the leaves of the place it came from, or null (an address opened directly, or a sheet alone). */
export function useStack(): StackPlace | null {
  const room = useRoom();
  const here = useRouterState({ select: (s) => ({ path: s.location.pathname, search: s.location.searchStr }) });
  const place = room.stack.current;
  return place ? stackOf(place.sheets, herePath(here.path, here.search)) : null;
}

/** The place the sheet was opened from, when that place holds it: where the head's first word leads, named as it is. */
export function useFrom(): { href: string; title: string } | null {
  const room = useRoom();
  const here = useRouterState({ select: (s) => ({ path: s.location.pathname, search: s.location.searchStr }) });
  const place = room.stack.current;
  return place && stackOf(place.sheets, herePath(here.path, here.search)) ? { href: place.id, title: place.title } : null;
}

function Neighbour({ item, children, className, label }: { item: StackItem; children: ReactNode; className?: string; label?: string }) {
  const router = useRouter();
  return (
    <a
      className={className}
      href={item.href}
      aria-label={label}
      onClick={(e) => {
        // a plain click is the room's trip; a modified one is the browser's own
        if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        void router.navigate({ href: item.href });
      }}
    >
      {children}
    </a>
  );
}

export default function StackNav({ part, fallback }: { part: StackPart; fallback?: ReactNode }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const place = useStack();
  const from = useFrom();
  if (part === 'from') {
    return from ? (
      <Neighbour item={{ href: from.href, path: from.href, title: from.title, kind: '' }} className="pp-head-section">
        <bdi dir="auto">{from.title}</bdi>
      </Neighbour>
    ) : (
      <>{fallback}</>
    );
  }
  if (!place || place.count < 2) return null;
  if (part === 'head') {
    const num = new Intl.NumberFormat(i18n.language);
    const previous = t('pp-previous', { defaultValue: 'Previous' });
    const next = t('pp-next', { defaultValue: 'Next' });
    return (
      <nav className="pp-head-place" aria-label={t('pp-stack', { defaultValue: 'Place in its stack' })}>
        {place.prev ? (
          <Neighbour item={place.prev} label={`${previous}: ${place.prev.title}`}>
            {previous}
          </Neighbour>
        ) : (
          <span className="pp-head-place-off" />
        )}
        <span className="pp-head-count">{t('pp-place', { defaultValue: '{{index}} of {{count}}', index: num.format(place.index), count: num.format(place.count) })}</span>
        {place.next ? (
          <Neighbour item={place.next} label={`${next}: ${place.next.title}`}>
            {next}
          </Neighbour>
        ) : (
          <span className="pp-head-place-off" />
        )}
      </nav>
    );
  }
  return (
    <>
      {place.next ? (
        <span className="pp-foot-next">
          <span>{t('pp-next', { defaultValue: 'Next' })}</span>
          <Neighbour item={place.next}>
            <bdi dir="auto">{place.next.title}</bdi>
          </Neighbour>
        </span>
      ) : null}
      {place.prev ? (
        <span className="pp-foot-next">
          <span>{t('pp-previous', { defaultValue: 'Previous' })}</span>
          <Neighbour item={place.prev}>
            <bdi dir="auto">{place.prev.title}</bdi>
          </Neighbour>
        </span>
      ) : null}
    </>
  );
}
