/**
 * The home composer's row exactly as the server drew it, for the one moment it needs to stay on screen.
 *
 * The signed-in row is a lazy chunk, so its Suspense boundary reaches the browser dehydrated: the server's markup is
 * kept only while nothing above it changes. Something always does just after hydration (the session store, the locale
 * and theme providers, `HomeComposer`'s own `useArrival`), React then client-renders the boundary over the server's
 * markup, and the fallback shows until the chunk arrives: a 69px empty row in place of the 105px composer for a round
 * trip (0.7 s on a slow phone), then back. The fix is to make the fallback that same markup, so even a discarded
 * boundary paints the row the visitor was already looking at.
 *
 * This is read from the document before React replaces anything, and only for the instance that hydrates it
 * ({@link takeServerComposerRow}); a client navigation to the home page has no server row and keeps the empty row,
 * with its fade (components/ui/arrive).
 */
let row: string | null | undefined;

/** The server-drawn signed-in row's markup, once, for the instance that hydrates it; null for any other. */
export function takeServerComposerRow(): string | null {
  if (row === undefined) {
    row = null;
    if (typeof document !== 'undefined') {
      const el = document.querySelector('[data-slot="home-composer"]');
      // Only the signed-in row: the sign-in prompt is not lazy and never needs holding.
      if (el?.querySelector('.home-composer__row--field')) row = el.innerHTML;
    }
  }
  const taken = row;
  row = null;
  return taken;
}
