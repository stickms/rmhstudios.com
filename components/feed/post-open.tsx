import { createContext, useCallback, useContext } from 'react';
import { useNavigate } from '@tanstack/react-router';

/**
 * Where a post surface opens a post. By default the router goes to the post's page; inside a post open over the 3D world
 * (components/world/WorldPost.tsx) the panel shows it in place, on an entry of its own, so the world is never left
 * (docs/world.md, "Owner amendment, 2026-12-06: posts open over the world"). Every way a card or its actions opens a
 * post goes through `usePostNavigate`: a card's click, `o`, Enter, its quoted original, a comment button.
 */
export const PostOpenContext = createContext<((href: string) => void) | null>(null);

export interface PostNavigateOptions {
  /** Leave the scroll reset to the destination's commit (`useScrollRestoration`), as a feed card does. */
  resetScroll?: boolean;
}

/** Open the post at `href` (`/u/<user>/post/<id>`): in the panel when there is one, otherwise on its page. */
export function openPostHref(
  href: string,
  open: ((href: string) => void) | null,
  navigate: (to: { to: string; resetScroll?: boolean }) => unknown,
  options: PostNavigateOptions = {},
): void {
  if (open) return open(href);
  void navigate({ to: href, ...(options.resetScroll === undefined ? {} : { resetScroll: options.resetScroll }) });
}

/** The one way a post surface opens a post (see `PostOpenContext`). */
export function usePostNavigate(): (href: string, options?: PostNavigateOptions) => void {
  const navigate = useNavigate();
  const open = useContext(PostOpenContext);
  return useCallback(
    (href: string, options?: PostNavigateOptions) =>
      openPostHref(href, open, ({ to, resetScroll }) => navigate({ to, resetScroll }), options),
    [navigate, open],
  );
}
