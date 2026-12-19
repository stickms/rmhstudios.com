import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from 'react';
import { m as motion } from 'framer-motion';
import { useTranslation } from 'react-i18next';
import { GripVertical, Pin, PinOff, Plus, Trash2 } from 'lucide-react';

import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { useSectionLabels } from '@/components/shell/use-section-labels';
import { useLayoutPrefs } from '@/components/shell/use-layout-prefs';
import { currentSection } from '@/components/shell/sections';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { motionStill } from '@/lib/appearance/prefs';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';
import { MAX_SIDEBAR_SEGMENTS, MAX_SIDEBAR_SEGMENT_NAME } from '@/lib/home-widgets';
import { DURATION, EASE } from '@/lib/motion';
import {
  ALWAYS_PINNED,
  addGroup,
  arrangeRows,
  groupStarts,
  moveGroup,
  movePlace,
  prefFromRows,
  removeGroup,
  renameGroup,
  rowKey,
  setPinned,
  stepPlace,
  type ArrangeRow,
} from '@/lib/sidebar-arrange';
import { SIDEBAR_PINNABLE, SIDEBAR_WORD_NAV_IDS, arrangeableLeaves, type NavLeaf } from '@/lib/sidebar-nav';
import { cn } from '@/lib/utils';
import { useLayoutStore } from '@/stores/layoutStore';

/**
 * SidebarEditMode (§15) — the whole desktop sidebar, arranged by dragging (owner, 2026-12-18: "fully drag and drop",
 * "from anywhere on the row that isn't covered by a button"). It is one list: each group's name and the places in it,
 * then the places that are not in the sidebar. A place is dragged to any spot in any group, or below the divider to
 * take it out; a group is dragged by its row, its places with it. There are no move buttons and no "Move to" menus.
 *
 * One switch says whether a place is in the sidebar, Pin or Unpin (owner, 2026-12-18: "combine the show/hide and
 * pin/unpin system"). Feed is always in it and has no switch. Admin is never listed: it closes the last group, for an
 * admin. A place out of the sidebar stays on the globe, `/sections`, search and its URL (§2.6). This is the one place
 * the sidebar is arranged: pages do not carry their own pin buttons.
 *
 * Every row also has a grip that takes focus: the up and down arrow keys move the row a step, across a group's name
 * into the next group and across the divider out of the sidebar, and a live region says where it went. On a touch
 * screen a row is dragged after a short press, so a swipe still scrolls the page.
 *
 * The rules are pure and tested (lib/sidebar-arrange.ts); `components/shell/Sidebar.tsx` draws the result.
 */

/** A new group's id: short and URL-safe, as `parseSidebarPref` requires. */
const newGroupId = () => `g${Date.now().toString(36).slice(-8)}`;

/** Pixels a mouse moves before a press becomes a drag, so a click is still a click. */
const DRAG_SLOP = 4;
/** A finger holds this long before its row lifts; moving first scrolls the page. */
const TOUCH_HOLD_MS = 280;

/** Controls inside a row that keep their own press: pressing one never starts a drag. */
const OWN_PRESS = 'button, input, select, textarea, a, [contenteditable="true"]';

interface Drag {
  key: string;
  pointerId: number;
  x: number;
  y: number;
  active: boolean;
  timer: number | null;
}

const PLACES: ReadonlyMap<string, NavLeaf> = arrangeableLeaves(SIDEBAR_PINNABLE.map((p) => p.id));

export function SidebarEditMode() {
  const { t } = useTranslation('feed');
  const { t: tl } = useTranslation('c-layout');
  const sectionLabels = useSectionLabels();
  const sidebar = useLayoutStore((s) => s.sidebar);
  const hydrated = useLayoutStore((s) => s.hydrated);
  const setSidebar = useLayoutStore((s) => s.setSidebar);
  const resetSidebar = useLayoutStore((s) => s.resetSidebar);
  // Steel M9: the saved arrangement is read on the client, so the list replaces a skeleton.
  const arrival = useArrival(hydrated);
  // A self-excluded member is not offered the coin games to arrange (W8); their saved place is kept where it is.
  const riskHidden = useRiskSurfacesHidden();

  useLayoutPrefs();

  const saved = useMemo(() => arrangeRows(sidebar), [sidebar]);
  // The list while a row is being dragged; saved on the drop, so a drag is one request.
  const [draft, setDraft] = useState<ArrangeRow[] | null>(null);
  const [dragKey, setDragKey] = useState<string | null>(null);
  const [said, setSaid] = useState('');
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const rows = draft ?? saved;
  const rowsRef = useRef(rows);
  rowsRef.current = rows;
  const drag = useRef<Drag | null>(null);
  const live = useRef<{
    move: (e: PointerEvent) => void;
    up: () => void;
    cancel: () => void;
    escape: (e: globalThis.KeyboardEvent) => void;
    end: (save: boolean) => void;
  } | null>(null);
  const [stable] = useState(() => ({
    move: (e: PointerEvent) => live.current?.move(e),
    up: () => live.current?.up(),
    cancel: () => live.current?.cancel(),
    escape: (e: globalThis.KeyboardEvent) => live.current?.escape(e),
  }));
  const elements = useRef(new Map<string, HTMLElement>());
  const listRef = useRef<HTMLUListElement>(null);

  const nameFor = (id: string) => {
    const leaf = PLACES.get(id);
    if (!leaf) return id;
    const section = SIDEBAR_WORD_NAV_IDS.has(leaf.id) ? currentSection(leaf.href) : null;
    return section ? sectionLabels[section] : t(leaf.tKey, { defaultValue: leaf.label });
  };
  const starts = groupStarts(rows);
  const groupLabel = (id: string) => {
    const at = starts.findIndex((s) => rows[s]!.kind === 'group' && (rows[s] as { id: string }).id === id);
    const row = rows[starts[at]!] as { name: string } | undefined;
    return row?.name || tl('sidebar-group-untitled', { defaultValue: 'Group {{n}}', n: at + 1 });
  };
  const visible = (row: ArrangeRow) => !(row.kind === 'place' && riskHidden && isRiskSurfacePath(PLACES.get(row.id)?.href ?? ''));

  const commit = (next: ArrangeRow[]) => setSidebar(prefFromRows(next, sidebar));

  /** Where a row now sits, in words, for the live region. */
  const where = (next: readonly ArrangeRow[], key: string) => {
    const i = next.findIndex((r) => rowKey(r) === key);
    const off = next.findIndex((r) => r.kind === 'off');
    const row = next[i];
    if (!row) return '';
    if (row.kind === 'group') {
      return tl('sidebar-said-group', { defaultValue: '{{group}} is group {{n}}.', group: groupLabel(row.id), n: groupStarts(next).indexOf(i) + 1 });
    }
    if (row.kind !== 'place') return '';
    if (i > off) return tl('sidebar-said-out', { defaultValue: '{{name}} is out of the sidebar.', name: nameFor(row.id) });
    let g = i;
    while (g > 0 && next[g]!.kind !== 'group') g--;
    const header = next[g] as { kind: 'group'; id: string; name: string };
    const n = groupStarts(next).indexOf(g) + 1;
    return tl('sidebar-said-place', {
      defaultValue: '{{name}} is in {{group}}, place {{n}}.',
      name: nameFor(row.id),
      group: header.name || tl('sidebar-group-untitled', { defaultValue: 'Group {{n}}', n }),
      n: i - g,
    });
  };

  // Keep the grip a key moved in focus: the row is re-inserted where it went.
  useEffect(() => {
    if (!focusKey) return;
    listRef.current?.querySelector<HTMLElement>(`[data-grip="${CSS.escape(focusKey)}"]`)?.focus();
  }, [focusKey, rows]);

  /** The list with the dragged row moved to where the pointer is. */
  const dragTo = (key: string, y: number): ArrangeRow[] => {
    const current = rowsRef.current;
    const from = current.findIndex((r) => rowKey(r) === key);
    const row = current[from];
    if (!row) return current;
    const mid = (k: string) => {
      const box = elements.current.get(k)?.getBoundingClientRect();
      return box ? box.top + box.height / 2 : null;
    };
    if (row.kind === 'group') {
      // Past the middle of another group's block (its name and its places) the dragged group takes that group's spot.
      const others = groupStarts(current).filter((s) => s !== from);
      let to = 0;
      for (const s of others) {
        const top = elements.current.get(rowKey(current[s]!))?.getBoundingClientRect().top;
        let e = s + 1;
        while (e < current.length && current[e]!.kind === 'place') e++;
        const lastKey = rowKey(current[e - 1]!);
        const bottom = elements.current.get(lastKey)?.getBoundingClientRect().bottom;
        if (top != null && bottom != null && (top + bottom) / 2 < y) to++;
      }
      return moveGroup(current, groupStarts(current).indexOf(from), to);
    }
    // A place goes before the first row whose middle is below the pointer.
    let target = current.length;
    for (let i = 0; i < current.length; i++) {
      if (i === from) continue;
      const m = mid(rowKey(current[i]!));
      if (m != null && y < m) {
        target = i;
        break;
      }
    }
    return movePlace(current, from, target > from ? target - 1 : target);
  };

  const sameOrder = (a: readonly ArrangeRow[], b: readonly ArrangeRow[]) =>
    a.length === b.length && a.every((r, i) => rowKey(r) === rowKey(b[i]!));

  // While a row is lifted on a touch screen, the finger moves the row, not the page.
  useEffect(() => {
    if (!dragKey) return;
    const stop = (e: TouchEvent) => e.preventDefault();
    window.addEventListener('touchmove', stop, { passive: false });
    return () => window.removeEventListener('touchmove', stop);
  }, [dragKey]);

  const lift = (d: Drag) => {
    d.active = true;
    setDraft(rowsRef.current);
    setDragKey(d.key);
  };
  const end = (save: boolean) => {
    const d = drag.current;
    drag.current = null;
    if (d?.timer != null) window.clearTimeout(d.timer);
    window.removeEventListener('pointermove', stable.move);
    window.removeEventListener('pointerup', stable.up);
    window.removeEventListener('pointercancel', stable.cancel);
    window.removeEventListener('keydown', stable.escape);
    if (d?.active) {
      const next = rowsRef.current;
      if (save && !sameOrder(next, saved)) {
        commit(next);
        setSaid(where(next, d.key));
      }
      setDraft(null);
      setDragKey(null);
    }
  };
  function onMove(e: PointerEvent) {
    const d = drag.current;
    if (!d || e.pointerId !== d.pointerId) return;
    if (!d.active) {
      const far = Math.hypot(e.clientX - d.x, e.clientY - d.y);
      if (e.pointerType === 'touch') {
        // Moving before the hold ends is a scroll.
        if (far > 8) end(false);
        return;
      }
      if (far < DRAG_SLOP) return;
      lift(d);
    }
    const next = dragTo(d.key, e.clientY);
    if (!sameOrder(next, rowsRef.current)) setDraft(next);
  }
  function onUp() {
    end(true);
  }
  function onCancel() {
    end(false);
  }
  function onEscape(e: globalThis.KeyboardEvent) {
    if (e.key === 'Escape') end(false);
  }
  // The window listeners are attached once per drag; these stable wrappers call this render's handlers, so a listener
  // added in one render is removed in another.
  live.current = { move: onMove, up: onUp, cancel: onCancel, escape: onEscape, end };

  const onPointerDown = (key: string) => (e: ReactPointerEvent<HTMLElement>) => {
    if (e.button !== 0 || drag.current) return;
    if ((e.target as Element).closest(OWN_PRESS) && !(e.target as Element).closest('[data-grip]')) return;
    const d: Drag = { key, pointerId: e.pointerId, x: e.clientX, y: e.clientY, active: false, timer: null };
    drag.current = d;
    if (e.pointerType === 'touch') {
      d.timer = window.setTimeout(() => {
        if (drag.current === d) lift(d);
      }, TOUCH_HOLD_MS);
    } else {
      // A mouse press on the row would start a text selection that the drag then sweeps.
      e.preventDefault();
    }
    window.addEventListener('pointermove', stable.move);
    window.addEventListener('pointerup', stable.up);
    window.addEventListener('pointercancel', stable.cancel);
    window.addEventListener('keydown', stable.escape);
  };
  // Release the listeners if the page closes mid-drag.
  useEffect(() => () => live.current?.end(false), [live]);

  const onGripKey = (key: string) => (e: KeyboardEvent<HTMLButtonElement>) => {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    e.preventDefault();
    const by = e.key === 'ArrowUp' ? -1 : 1;
    const i = rows.findIndex((r) => rowKey(r) === key);
    const row = rows[i];
    if (!row) return;
    let next: ArrangeRow[];
    if (row.kind === 'group') {
      const at = groupStarts(rows).indexOf(i);
      next = moveGroup(rows, at, at + by);
    } else {
      // Step past rows a self-excluded member does not see, as if they were not there.
      next = stepPlace(rows, i, by);
      while (!sameOrder(next, rows)) {
        const j = next.findIndex((r) => rowKey(r) === key);
        const passed = next[j - by];
        if (!passed || visible(passed)) break;
        next = stepPlace(next, j, by);
      }
    }
    if (sameOrder(next, rows)) return;
    commit(next);
    setFocusKey(key);
    setSaid(where(next, key));
  };

  const pin = (id: string, on: boolean) => {
    const next = setPinned(rows, id, on);
    commit(next);
    setSaid(where(next, `p:${id}`));
  };

  const still = typeof document !== 'undefined' && motionStill();
  const glide = { duration: still ? 0 : DURATION.slide, ease: EASE.standard };
  const offAt = rows.findIndex((r) => r.kind === 'off');
  const outCount = rows.length - offAt - 1;
  const register = (key: string) => (el: HTMLElement | null) => {
    if (el) elements.current.set(key, el);
    else elements.current.delete(key);
  };

  const gripLabel = (name: string) => tl('sidebar-grip', { defaultValue: 'Move {{name}}', name });

  return (
    <div className="space-y-4">
      <div className="flex items-start justify-between gap-3">
        <p id="sidebar-arrange-hint" className="min-w-0 text-xs text-site-text-muted">
          {tl('sidebar-arrange-hint', {
            defaultValue:
              'Drag any row to move it. A place can go into another group or below the line to leave the sidebar, and a group moves with its places. With the keyboard, focus a grip and use the up and down arrow keys.',
          })}
        </p>
        <Button variant="ghost" size="xs" onClick={resetSidebar}>
          {tl('reset', { defaultValue: 'Reset to default' })}
        </Button>
      </div>
      <p className="sr-only" aria-live="polite">
        {said}
      </p>

      {hydrated ? (
        <div className={cn('space-y-4', arrival)}>
          <ul ref={listRef} className="flex flex-col">
            {rows.map((row, i) => {
              if (!visible(row)) return null;
              const key = rowKey(row);
              const lifted = dragKey === key;
              const out = i > offAt;
              const base = cn(
                'flex min-h-11 items-center gap-2 rounded-site px-1 select-none',
                row.kind !== 'off' && 'cursor-grab',
                lifted && 'cursor-grabbing bg-site-bg-subtle ring-1 ring-site-border',
              );
              if (row.kind === 'off') {
                return (
                  <motion.li
                    key={key}
                    ref={register(key)}
                    layout="position"
                    transition={glide}
                    className="mt-4 flex flex-col gap-1 border-t border-site-border pt-4"
                  >
                    <h3 className="t-label">{tl('sidebar-out-heading', { defaultValue: 'Not in the sidebar' })}</h3>
                    {outCount === 0 && (
                      <p className="text-xs text-site-text-muted">
                        {tl('sidebar-out-empty', { defaultValue: 'Everything is in the sidebar. Drag a place here to take it out.' })}
                      </p>
                    )}
                  </motion.li>
                );
              }
              if (row.kind === 'group') {
                const label = groupLabel(row.id);
                const n = starts.indexOf(i) + 1;
                const empty = rows[i + 1]?.kind !== 'place' || i + 1 === offAt;
                return (
                  <motion.li
                    key={key}
                    ref={register(key)}
                    layout="position"
                    transition={glide}
                    data-gesture=""
                    onPointerDown={onPointerDown(key)}
                    className={cn(base, 'flex-wrap', n > 1 && 'mt-3')}
                  >
                    <IconButton
                      icon={GripVertical}
                      size="icon-sm"
                      variant="ghost"
                      data-grip={key}
                      className="cursor-grab touch-none"
                      aria-describedby="sidebar-arrange-hint"
                      onKeyDown={onGripKey(key)}
                      label={gripLabel(label)}
                    />
                    <GroupName
                      value={row.name}
                      placeholder={tl('sidebar-group-untitled', { defaultValue: 'Group {{n}}', n })}
                      label={tl('sidebar-group-name', { defaultValue: 'Name of {{group}}', group: label })}
                      onCommit={(name) => {
                        if (name !== row.name) commit(renameGroup(rows, row.id, name));
                      }}
                    />
                    <IconButton
                      icon={Trash2}
                      size="icon-sm"
                      variant="ghost"
                      disabled={starts.length <= 1}
                      onClick={() => commit(removeGroup(rows, n - 1))}
                      label={tl('sidebar-group-remove', {
                        defaultValue: 'Remove {{group}} (its places move to the group beside it)',
                        group: label,
                      })}
                    />
                    {empty && (
                      <p className="basis-full ps-11 pb-1 text-xs text-site-text-muted">
                        {tl('sidebar-group-empty-drag', { defaultValue: 'No places yet. Drag one here.' })}
                      </p>
                    )}
                  </motion.li>
                );
              }
              const leaf = PLACES.get(row.id);
              if (!leaf) return null;
              const Icon = leaf.icon;
              const name = nameFor(row.id);
              return (
                <motion.li
                  key={key}
                  ref={register(key)}
                  layout="position"
                  transition={glide}
                  data-gesture=""
                  onPointerDown={onPointerDown(key)}
                  className={cn(base, !out && 'ps-5')}
                >
                  <IconButton
                    icon={GripVertical}
                    size="icon-sm"
                    variant="ghost"
                    data-grip={key}
                    className="cursor-grab touch-none"
                    aria-describedby="sidebar-arrange-hint"
                    onKeyDown={onGripKey(key)}
                    label={gripLabel(name)}
                  />
                  <Icon className="h-4 w-4 shrink-0 text-site-text-muted" aria-hidden />
                  <span className={cn('min-w-0 flex-1 truncate text-sm', out ? 'text-site-text-muted' : 'text-site-text')}>{name}</span>
                  {ALWAYS_PINNED.has(row.id) ? null : out ? (
                    <Button variant="default" size="xs" onClick={() => pin(row.id, true)}>
                      <Pin aria-hidden />
                      {tl('pin', { defaultValue: 'Pin' })}
                      <span className="sr-only"> {name}</span>
                    </Button>
                  ) : (
                    <IconButton icon={PinOff} size="icon-sm" variant="ghost" onClick={() => pin(row.id, false)} label={tl('unpin', { defaultValue: 'Unpin {{name}}', name })} />
                  )}
                </motion.li>
              );
            })}
          </ul>
          {starts.length < MAX_SIDEBAR_SEGMENTS && (
            <Button variant="default" size="sm" onClick={() => commit(addGroup(rows, newGroupId()))}>
              <Plus aria-hidden />
              {tl('sidebar-group-add', { defaultValue: 'Add a group' })}
            </Button>
          )}
        </div>
      ) : (
        <Skeleton className="h-48 w-full" />
      )}
    </div>
  );
}

/**
 * A group's name, edited in place and saved when the field is left or Enter is pressed (not per keystroke: each save
 * is a request to the account, and the API allows 30 a minute).
 */
function GroupName({
  value,
  placeholder,
  label,
  onCommit,
}: {
  value: string;
  placeholder: string;
  label: string;
  onCommit: (name: string) => void;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => onCommit(draft.replace(/\s+/g, ' ').trim());
  return (
    <Input
      value={draft}
      maxLength={MAX_SIDEBAR_SEGMENT_NAME}
      placeholder={placeholder}
      aria-label={label}
      className="h-9 min-w-0 flex-1 font-semibold"
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          commit();
          e.currentTarget.blur();
        }
      }}
    />
  );
}
