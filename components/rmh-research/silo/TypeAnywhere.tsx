/**
 * The one search input of the room, and the keys of every place. Mounted by RoomHost while the room runs (loaded on
 * demand, so the layout's entry does not carry it). In every place, while no sheet is out (`phase === 'room'`):
 *
 *  - typing a character anywhere that is not a field brings the title sheet to the reader as the search sheet, with
 *    that character typed; Enter sends the question to the search page (AskField does that), Escape puts the sheet back;
 *  - the arrow keys turn the room (Left, Right) and move its rows (Up, Down), PageUp and PageDown move two rows.
 *
 * The input is real and in the tab order, and drawn nowhere: the title sheet in the room shows what is typed. In a
 * results place the sheet starts with the question that made the place. In the flat document nothing here runs: the
 * sheet's head has its own search field.
 *
 * Cost here: no frame loop; one keydown listener and the suggestion query the field itself runs while it is open.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AskField } from '../paper/AskField';
import { earlyKeys, useRoom } from './RoomHost';
import { typeInto } from './type-into';
import type { SiloSearch } from './silo-types';

/** Rows the page keys move. */
const PAGE_ROWS = 2;

/** The question of a results place's address, or ''. */
const questionOf = (placeId: string | undefined): string => {
  if (!placeId?.startsWith('/rmh-research/search?')) return '';
  return new URLSearchParams(placeId.split('?')[1]).get('q') ?? '';
};

export default function TypeAnywhere() {
  const { t } = useTranslation('c-rmh-research');
  const room = useRoom();
  const rootRef = useRef<HTMLDivElement | null>(null);
  const [text, setText] = useState('');
  const [active, setActive] = useState(false);
  const asked = questionOf(room.place?.id);
  const label = t('rr-nav-search', { defaultValue: 'Search' });

  const replaying = useRef<{ enter: boolean } | null>(null);
  const input = (): HTMLInputElement | null => rootRef.current?.querySelector<HTMLInputElement>('[data-ask-input]') ?? null;
  const openSearch = (first?: string): void => {
    const field = input();
    if (!field) return;
    setActive(true);
    field.focus({ preventScroll: true });
    // The first key is written into the field itself, after the focus: the field's focus report carries the old
    // words, and its state catches up later than the reader's next key.
    if (first !== undefined) {
      setText(first);
      typeInto(field, first);
    }
  };
  /** The keys typed before this chunk was listening (RoomHost.tsx `earlyKeys`), put into the field, and sent if Enter followed. */
  const replay = (): void => {
    const typed = earlyKeys.text;
    earlyKeys.text = '';
    const enter = earlyKeys.enter;
    earlyKeys.enter = false;
    if (!typed || Date.now() - earlyKeys.at > 8000) return;
    // Not inside the effect that calls this: the field's focus report is then handled after the text is written and
    // writes the old (empty) words back. From a timer it is handled where a key press's is. An Enter that comes
    // before the timer runs is the reader's too (`replaying`).
    replaying.current = { enter };
    window.setTimeout(() => {
      const pending = replaying.current;
      replaying.current = null;
      // keys that came between the effect and this timer are already in the field: they follow the early ones
      openSearch(typed + (input()?.value ?? ''));
      if (pending?.enter) window.setTimeout(() => input()?.form?.requestSubmit(), 0);
    }, 0);
  };
  /** `byKey`: Escape in the field. The focus goes to the page's own main, so the next Tab starts there. */
  const cancelSearch = (byKey = false): void => {
    setActive(false);
    if (!byKey) input()?.blur();
    else document.getElementById('main')?.focus({ preventScroll: true });
  };
  // The key handler is set up once and calls whatever these are now.
  const live = { openSearch, cancelSearch, room, active, replay, replaying };
  const liveRef = useRef(live);
  liveRef.current = live;

  // ── the room asks: the title sheet was clicked, or the wall was ──
  useEffect(() => {
    const home = room.home;
    home.current = { openSearch: () => liveRef.current.openSearch(), cancelSearch: () => liveRef.current.cancelSearch() };
    return () => {
      home.current = null;
    };
  }, [room.home]);

  // ── the title sheet shows what the field holds ──
  const api = room.api;
  // The keys are the room's from the moment the room is at rest (api up, scene mode, no sheet out). Until then (the
  // room's first fall, which is later than this chunk's mount) they are kept (`earlyKeys`) and replayed here, once.
  const ready = !!api && room.mode === 'scene' && room.phase === 'room';
  useEffect(() => {
    earlyKeys.live = ready;
    if (ready && earlyKeys.text) liveRef.current.replay();
  }, [ready]);
  useEffect(
    () => () => {
      earlyKeys.live = false;
    },
    [],
  );
  const search: SiloSearch = { active, text: active || text ? text : asked, label };
  const searchKey = JSON.stringify(search);
  useEffect(() => {
    api?.setSearch(JSON.parse(searchKey) as SiloSearch);
  }, [api, searchKey]);
  const idleKey = JSON.stringify({ active: false, text: '', label });
  useEffect(
    () => () => {
      // leaving: the title sheet is at rest
      api?.setSearch(JSON.parse(idleKey) as SiloSearch);
    },
    [api, idleKey],
  );

  // ── the keyboard ──
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      const now = liveRef.current;
      if (e.key === 'Enter' && now.replaying.current) {
        now.replaying.current.enter = true;
        e.preventDefault();
        return;
      }
      const target = e.target instanceof Element ? e.target : null;
      const field = target?.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])') ?? null;
      if (field && field === input()) {
        if (e.key === 'Escape') {
          now.cancelSearch(true);
          e.preventDefault();
        }
        return;
      }
      // Keys typed into another field, or anywhere in a dialog, are not the room's.
      if (field || target?.closest('[role="dialog"], [role="alertdialog"], dialog, [role="menu"], [role="listbox"]')) return;
      // Nor are keys pressed while a sheet is out, or before the room is up.
      const api = now.room.api;
      if (now.room.mode !== 'scene' || !api || now.room.phase !== 'room') return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      // Typing anywhere starts the search with that character. "/" is the field's own key (AskField).
      if (e.key.length === 1 && e.key !== ' ' && e.key !== '/') {
        now.openSearch(e.key);
        e.preventDefault();
        return;
      }
      switch (e.key) {
        case 'ArrowLeft':
          api.turnBy(-1);
          break;
        case 'ArrowRight':
          api.turnBy(1);
          break;
        case 'ArrowUp':
          api.rowBy(1);
          break;
        case 'ArrowDown':
          // down reads the list on as well (from the eye row there is nothing below it); the scene steps back otherwise
          api.rowBy(-1);
          break;
        case 'PageUp':
          api.rowBy(PAGE_ROWS);
          break;
        case 'PageDown':
          api.rowBy(-PAGE_ROWS);
          break;
        case 'Escape':
          if (!now.active) return;
          now.cancelSearch();
          break;
        default:
          return;
      }
      e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <div
      ref={rootRef}
      className="silo-ask"
      role="none"
      // The title sheet is the one that travels: it is told before the field sends its question.
      onSubmitCapture={() => room.api?.intend({ kind: 'title' })}
    >
      <AskField
        variant="page"
        initial={text}
        // the question is sent: the sheet lets go so the travel to the results is seen
        onDone={() => liveRef.current.cancelSearch()}
        label={t('pp-silo-ask', { defaultValue: 'Search papers and researchers' })}
        onText={(value, focused) => {
          setText(value);
          setActive(focused);
        }}
      />
    </div>
  );
}
