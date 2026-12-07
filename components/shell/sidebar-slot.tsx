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
export interface SidebarSlot {
  node: HTMLElement | null;
  section: SectionId | null;
}

const EMPTY: SidebarSlot = { node: null, section: null };

/**
 * The slot after the sidebar's ref callback ran with `node` for `section`. A detach (`null`) only clears the slot it
 * was for: when the slot moves from one word to another, React detaches the old node and attaches the new one, and a
 * late detach must not clear the new one.
 */
export function nextSlot(prev: SidebarSlot, node: HTMLElement | null, section: SectionId): SidebarSlot {
  if (node) return prev.node === node && prev.section === section ? prev : { node, section };
  return prev.node && prev.section === section ? EMPTY : prev;
}

/** Where `section`'s page index goes: the slot's node while the slot is under that section's word, or nowhere. */
export function slotFor(slot: SidebarSlot, section: SectionId): HTMLElement | null {
  return slot.section === section ? slot.node : null;
}

const SidebarSlotContext = createContext<{
  slot: SidebarSlot;
  setSlot: (node: HTMLElement | null, section: SectionId) => void;
}>({
  slot: EMPTY,
  setSlot: () => {},
});

/** Wraps the sidebar and the page so the second can portal into the first. Renders no element. */
export function SidebarSlotProvider({ children }: { children: ReactNode }) {
  const [slot, setState] = useState<SidebarSlot>(EMPTY);
  const setSlot = useCallback(
    (node: HTMLElement | null, section: SectionId) => setState((prev) => nextSlot(prev, node, section)),
    [],
  );
  const value = useMemo(() => ({ slot, setSlot }), [slot, setSlot]);
  return <SidebarSlotContext value={value}>{children}</SidebarSlotContext>;
}

/** A callback ref for the element that IS the slot, under `section`'s word. Used once, by `Sidebar`. */
export function useSidebarSlotRef(section: SectionId | null): (node: HTMLElement | null) => void {
  const { setSlot } = useContext(SidebarSlotContext);
  return useCallback(
    (node: HTMLElement | null) => {
      if (section) setSlot(node, section);
    },
    [section, setSlot],
  );
}

/** A page's local index, portalled under `section`'s word in the sidebar while that is where the slot is. */
export function SidebarLocal({ section, children }: { section: SectionId; children: ReactNode }) {
  const node = slotFor(useContext(SidebarSlotContext).slot, section);
  return node ? createPortal(children, node) : null;
}

/**
 * The marker that reserves a local index's room in the server's HTML, as `<NoMargin />` marks a page with no margin:
 * editions.css reads it with `:has()` and gives the slot `rows` rows' height and the globe's room, so the sidebar's
 * words land where they will stay. Renders nothing visible.
 */
export function SidebarLocalRoom({ rows }: { rows: number }) {
  return <span hidden data-shell-sidebar-local={String(rows)} />;
}
