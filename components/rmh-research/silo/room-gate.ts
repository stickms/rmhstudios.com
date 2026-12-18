/**
 * The wait between a page and the next one (Room.tsx sets it, the layout route's `beforeLoad` awaits it).
 *
 * A page leaves as its own element, turning away from the reader, and for that part of the trip the element must go
 * on showing the page that is leaving. The router swaps a route's content in when its load ends, so the room holds
 * the load until the sheet is edge-on and its content can no longer be seen (about a third of a second, and never
 * longer than the cap Room.tsx sets). With no room, in the flat page and under Still there is no wait.
 *
 * This file imports nothing, so the route file can read it without pulling the room in.
 */
let wait: Promise<void> | null = null;

/** Hold the next load until `until` settles. */
export function holdGate(until: Promise<void>): void {
  wait = until;
  const clear = () => {
    if (wait === until) wait = null;
  };
  void until.then(clear, clear);
}

/** What the next load waits for, if anything. */
export function roomGate(): Promise<void> | undefined {
  return typeof window === 'undefined' ? undefined : (wait ?? undefined);
}
