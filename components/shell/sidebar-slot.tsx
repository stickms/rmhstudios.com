import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import type { SectionId } from './sections';

/**
 * The place under a section's word in the desktop sidebar where that section's page may put its own local index (owner,
 * 2026-12-06: Explore's sidebar should fit Explore). Explore puts its sections there, so the shell's sidebar is the one
 * index beside the page instead of a second rail beside it.
 *
 * Delivered by portal, for the reason `margin-slot.tsx` gives. The sidebar mounts the slot under the section of the
 * page on screen (the rendered pathname, not the URL, which moves the instant a navigation starts), and records which
 * section it is under: `SidebarLocal` names its section and renders only into that one, so a page's index never shows
 * under another section's word while the next page loads.
 *
 * The node is `null` during SSR and until the sidebar has mounted. The sidebar is in the document at every width (it is
 * only not displayed below 1024px), so on a phone the index is portalled into a hidden box. What a page puts here must
 * never be load-bearing (Explore's hero index is the keyboard's copy), and its room is reserved in the server's HTML by
 * a marker (`SidebarLocalRoom`), so nothing moves when it arrives.
 */
/**
 * What a slot is keyed by: a section (Explore's sections under "Explore"), or a place whose pages carry their own index
 * (the Toolbox's pinned tools under "Toolbox", owner 2026-12-18). {@link localSlotKey} says which one a path is in.
 */
export type SidebarSlotKey = SectionId | 'tools';

/** The slot key of the place `pathname` is in, given the section it is in (`currentSection`). */
export function localSlotKey(pathname: string, section: SectionId | null): SidebarSlotKey | null {
  if (section) return section;
  return pathname === '/tools' || pathname.startsWith('/tools/') ? 'tools' : null;
}

/** The slot key of a sidebar place: its section's, or its own when it carries an index. */
export function placeSlotKey(href: string, section: SectionId | null): SidebarSlotKey | null {
  if (section) return section;
  return href === '/tools' ? 'tools' : null;
}

export interface SidebarSlot {
  node: HTMLElement | null;
  section: SidebarSlotKey | null;
}

const EMPTY: SidebarSlot = { node: null, section: null };

/**
 * The slot after the sidebar's ref callback ran with `node` for `section`. A detach (`null`) only clears the slot it
 * was for: when the slot moves from one word to another, React detaches the old node and attaches the new one, and a
 * late detach must not clear the new one.
 */
export function nextSlot(prev: SidebarSlot, node: HTMLElement | null, section: SidebarSlotKey): SidebarSlot {
  if (node) return prev.node === node && prev.section === section ? prev : { node, section };
  return prev.node && prev.section === section ? EMPTY : prev;
}

/** Where `section`'s page index goes: the slot's node while the slot is under that section's word, or nowhere. */
export function slotFor(slot: SidebarSlot, section: SidebarSlotKey): HTMLElement | null {
  return slot.section === section ? slot.node : null;
}

const SidebarSlotContext = createContext<{
  slot: SidebarSlot;
  setSlot: (node: HTMLElement | null, section: SidebarSlotKey) => void;
}>({
  slot: EMPTY,
  setSlot: () => {},
});

/** Wraps the sidebar and the page so the second can portal into the first. Renders no element. */
export function SidebarSlotProvider({ children }: { children: ReactNode }) {
  const [slot, setState] = useState<SidebarSlot>(EMPTY);
  const setSlot = useCallback(
    (node: HTMLElement | null, section: SidebarSlotKey) => setState((prev) => nextSlot(prev, node, section)),
    [],
  );
  const value = useMemo(() => ({ slot, setSlot }), [slot, setSlot]);
  return <SidebarSlotContext value={value}>{children}</SidebarSlotContext>;
}

/** A callback ref for the element that IS the slot, under `section`'s word. Used once, by `Sidebar`. */
export function useSidebarSlotRef(section: SidebarSlotKey | null): (node: HTMLElement | null) => void {
  const { setSlot } = useContext(SidebarSlotContext);
  return useCallback(
    (node: HTMLElement | null) => {
      if (section) setSlot(node, section);
    },
    [section, setSlot],
  );
}

/** A page's local index, portalled under `section`'s word in the sidebar while that is where the slot is. */
export function SidebarLocal({ section, children }: { section: SidebarSlotKey; children: ReactNode }) {
  const node = slotFor(useContext(SidebarSlotContext).slot, section);
  return node ? createPortal(children, node) : null;
}

/**
 * The marker that reserves a local index's room in the server's HTML, as `<NoMargin />` marks a page with no margin:
 * site-shell.css reads it with `:has()` and gives the slot `rows` rows' height and the globe's room, so the sidebar's
 * words land where they will stay. Renders nothing visible. A browser without `:has()` gets the same room once the
 * page has hydrated: the marker writes its row count on the shell (`data-sidebar-local-rows`), which site-shell.css reads
 * there instead, and takes it off again when the page goes.
 */
export function SidebarLocalRoom({ rows }: { rows: number }) {
  const mark = useCallback(
    (el: HTMLSpanElement | null) => {
      const shell = el?.closest<HTMLElement>('.site-shell');
      if (!shell) return undefined;
      shell.dataset.sidebarLocalRows = String(rows);
      shell.style.setProperty('--sidebar-local-rows', String(rows));
      return () => {
        delete shell.dataset.sidebarLocalRows;
        shell.style.removeProperty('--sidebar-local-rows');
      };
    },
    [rows],
  );
  return <span ref={mark} hidden data-shell-sidebar-local={String(rows)} />;
}
