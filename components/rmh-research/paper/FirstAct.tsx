/**
 * The sheet's first act, repeated in its foot. The layout owns the foot's slot (`SheetFirstSlot`); a page fills it by
 * rendering `<FirstAct>` (or by giving `SheetRecord` a `first` act, which does it). The act stays the page's own
 * React element, so its handlers and state are the page's. Nothing is drawn on the server: the foot has its other
 * blocks without it.
 */
import { createContext, useContext, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

/** The element in the foot the first act is drawn into. null until the foot has mounted. */
export const SheetFirstSlot = createContext<HTMLElement | null>(null);

export function FirstAct({ children }: { children: ReactNode }) {
  const slot = useContext(SheetFirstSlot);
  return slot ? createPortal(children, slot) : null;
}
