/**
 * What the live game tells the reader. The site's toasts are drawn outside the pane, so in full screen nobody
 * would see them: there the note lies over the pane itself.
 */

import { useEffect, useSyncExternalStore } from 'react';
import { toast } from '@/lib/toast';

const SHOWN_MS = 6000;
let note: { text: string } | null = null;
const listeners = new Set<() => void>();
const show = (next: typeof note) => {
  note = next;
  for (const l of listeners) l();
};
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

export function say(text: string, kind: 'info' | 'error' = 'info'): void {
  if (document.fullscreenElement) show({ text });
  else toast[kind](text);
}

/** The pane's own note, in full screen. */
export function PaneNote() {
  const now = useSyncExternalStore(subscribe, () => note, () => null);
  useEffect(() => {
    if (!now) return undefined;
    const id = window.setTimeout(() => show(null), SHOWN_MS);
    return () => window.clearTimeout(id);
  }, [now]);
  return (
    <div role="status" className="pointer-events-none absolute inset-x-0 top-14 z-[90] flex justify-center px-4">
      {now ? (
        <p className="max-w-lg rounded-app-md border border-app-border bg-app-bg px-4 py-2 text-sm text-app-text shadow-app-md">{now.text}</p>
      ) : null}
    </div>
  );
}
