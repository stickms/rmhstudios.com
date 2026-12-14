import { useRenderedPathname } from '@/components/shell/shell-router-state';

/**
 * The instrument readout above every page title (Orbit's signature, components/shell/orbit-signature.css, mark 2):
 * the orbit glyph, then where you are as an address, `rmhstudios.com/communities`, in mono. It answers "where am I"
 * at a glance on every page, in the same place, and is the one line every page's head shares.
 *
 * Hidden from assistive technology: the page's title names the page, and an address read aloud adds nothing to it.
 * An address is not a word to translate, so it is the same in every language, set left to right inside an Arabic page.
 * It reads the RENDERED path (the page on screen), not the URL, so while the next page loads the readout still names
 * this one.
 */
export function PageKicker() {
  const path = displayPath(useRenderedPathname());
  return (
    <p className="page-kicker" aria-hidden>
      <span className="page-kicker__orbit" />
      <bdi dir="ltr">
        rmhstudios.com<span className="page-kicker__path">{path}</span>
      </bdi>
    </p>
  );
}

/** `/u/some%20one/` → `/u/some one`; the front page is `/`. */
export function displayPath(pathname: string): string {
  let path = pathname;
  try {
    path = decodeURIComponent(pathname);
  } catch {
    // A malformed escape: show it as it is.
  }
  if (path.length > 1) path = path.replace(/\/+$/, '');
  return path || '/';
}
