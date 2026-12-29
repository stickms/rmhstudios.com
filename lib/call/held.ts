/**
 * A Rust page keeps a call through page changes by showing the next page in a frame over itself
 * (web-rs/crates/ui/src/browser/stay.rs). The page inside starts no call code of its own: the one around it rings, and
 * places the calls its buttons ask for.
 */

function holder(): { state: string; window: Window } | null {
  if (typeof window === 'undefined' || window.parent === window) return null;
  try {
    const state = (window.parent as Window & { __rmhStay?: unknown }).__rmhStay;
    return typeof state === 'string' ? { state, window: window.parent } : null;
  } catch {
    // Framed by another site.
    return null;
  }
}

export const framedByCallHolder = (): boolean => holder() !== null;

/** The page around this one is on a call. */
export const holderBusy = (): boolean => holder()?.state === 'busy';

/** Hands the message to the page around this one. False when there is none. */
export function askHolder(message: { type: string; [key: string]: unknown }): boolean {
  const around = holder();
  around?.window.postMessage(message, window.location.origin);
  return around !== null;
}
