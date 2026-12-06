import { createContext, useContext, useMemo, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

/**
 * The place under the current section's word in the desktop sidebar where a page may put its own local index (owner,
 * 2026-12-06: Explore's sidebar should fit Explore). Explore puts its sections there, so the shell's sidebar is the one
 * index beside the page instead of a second rail beside it.
 *
 * Delivered by portal, for the reason `margin-slot.tsx` gives. The node is `null` during SSR, below 1024px (where the
 * sidebar is not displayed, `SidebarLocal` renders nothing that shows) and on a page whose section has no word in the
 * sidebar, so what a page puts here must never be load-bearing: Explore's hero index is the keyboard's copy.
 */
interface SidebarSlot {
  node: HTMLElement | null;
  setNode: (node: HTMLElement | null) => void;
}

const SidebarSlotContext = createContext<SidebarSlot>({
  node: null,
  setNode: () => {},
});

/** Wraps the sidebar and the page so the second can portal into the first. Renders no element. */
export function SidebarSlotProvider({ children }: { children: ReactNode }) {
  const [node, setNode] = useState<HTMLElement | null>(null);
  const value = useMemo(() => ({ node, setNode }), [node]);
  return <SidebarSlotContext value={value}>{children}</SidebarSlotContext>;
}

/** A callback ref for the element that IS the slot. Used once, by `Sidebar`, under the current section's word. */
export function useSidebarSlotRef(): (node: HTMLElement | null) => void {
  return useContext(SidebarSlotContext).setNode;
}

/** A page's local index, portalled under the current section's word in the sidebar. */
export function SidebarLocal({ children }: { children: ReactNode }) {
  const slot = useContext(SidebarSlotContext).node;
  if (!slot) return null;
  return createPortal(children, slot);
}
