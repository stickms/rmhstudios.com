/**
 * First-visit critical CSS: the pure part (no I/O, safe to unit test).
 *
 * The render-blocking stylesheets of a page cost a request after the HTML plus their own download, on the visit that
 * has nothing cached. Measured on a cold slow-4G phone, drawing the same page from the same bytes with them inlined was
 * 200-340 ms earlier to first paint. A visit that already has them cached gains nothing from inlining and pays their
 * bytes again inside the HTML, so inlining is for first visits only, and "has them" has to be known to the server: a
 * cookie the page sets once the external sheet has really loaded.
 *
 * What the rewrite does to `<head>`, per stylesheet link the server sent:
 *   - an inline `<style data-rmh-css="/assets/x.css">` with the file's CSS goes exactly where the link was, so the
 *     cascade order is the one the page was written with;
 *   - the link stays, marked `media="print"` and `data-rmh-defer`. It no longer blocks the first paint, it still warms
 *     the HTTP cache for the next page, and React (which treats a precedence stylesheet as a resource and looks for the
 *     element by its href on hydration) still finds it, so hydration does not insert the sheet and wait for it.
 * One small script at the end of the head sets the cookie when every deferred sheet has loaded.
 *
 * See docs/critical-css.md for the flag, the cache rule it needs and how it was measured.
 */

/** The cookie that says "the current stylesheet is in this browser's cache". Its value is {@link cssVersionOf}. */
export const CSS_COOKIE = 'rmh-css';

const LINK_RE = /<link\b[^>]*>/gi;

function attr(tag: string, name: string): string | null {
  const m = new RegExp(`\\s${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, 'i').exec(tag);
  return m ? (m[1] ?? m[2] ?? m[3] ?? '') : null;
}

/** The stylesheet links a rewrite would inline: `rel=stylesheet` with an `/assets/*.css` href. */
export function stylesheetLinks(head: string): { tag: string; href: string }[] {
  const out: { tag: string; href: string }[] = [];
  for (const m of head.matchAll(LINK_RE)) {
    const tag = m[0];
    const rel = attr(tag, 'rel');
    const href = attr(tag, 'href');
    if (!rel || !/(^|\s)stylesheet(\s|$)/i.test(rel) || !href) continue;
    if (!/^\/assets\/[^?#"']+\.css$/.test(href)) continue;
    if (attr(tag, 'media') !== null) continue; // already conditional: leave it alone
    out.push({ tag, href });
  }
  return out;
}

/**
 * The version a cookie must carry for the page to be served with plain links: the content hash in the name of the
 * big shared sheet (`/assets/site-tier-<hash>.css`). It changes on every deploy that changes the CSS, which is when a
 * browser's cached copy stops being the current one. Null when the page has no such sheet (nothing is inlined then).
 */
export function cssVersionOf(head: string): string | null {
  for (const { href } of stylesheetLinks(head)) {
    const m = /\/site-tier-([A-Za-z0-9_-]+)\.css$/.exec(href);
    if (m) return m[1]!;
  }
  return null;
}

/** True when the request's cookies say this browser already holds the sheet for `version`. */
export function hasCachedCss(cookieHeader: string | null | undefined, version: string): boolean {
  if (!cookieHeader) return false;
  for (const part of cookieHeader.split(';')) {
    const eq = part.indexOf('=');
    if (eq < 0) continue;
    if (part.slice(0, eq).trim() === CSS_COOKIE) return part.slice(eq + 1).trim() === version;
  }
  return false;
}

/**
 * The script that sets the cookie once every deferred sheet has loaded. Contains no user input.
 *
 * A page drawn by Rust carries only the rules it can use (`web-rs/crates/server/src/critical.rs`) and marks such a link
 * `data-rmh-part`. Once no sheet is on its way, each whole sheet that came takes the place of its part, all at once, so
 * the page is restyled one time.
 */
export function cookieScript(version: string): string {
  // `version` is a content hash from a file name ([A-Za-z0-9_-]), but is still passed through JSON.stringify.
  const v = JSON.stringify(version);
  return (
    `(function(){var l=document.querySelectorAll('link[data-rmh-defer]');var n=l.length,k=true;if(!n)return;` +
    // Chromium gives a sheet that failed to load an empty one.
    `function g(s){try{return s.sheet.cssRules.length}catch(e){return 0}}` +
    `function d(){if(--n)return;for(var i=0;i<l.length;i++){var s=l[i],p=s.previousSibling;` +
    `if(!g(s))k=false;else if(s.hasAttribute('data-rmh-part')){s.removeAttribute('data-rmh-part');s.removeAttribute('data-rmh-defer');s.media='all';p.remove()}}` +
    `if(k)try{document.cookie='${CSS_COOKIE}='+${v}+';max-age=31536000;path=/;samesite=lax'}catch(e){}}` +
    `for(var i=0;i<l.length;i++){var s=l[i];if(s.sheet){d()}else{s.addEventListener('load',d);s.addEventListener('error',d)}}})();`
  );
}

export interface InlineResult {
  html: string;
  /** How many stylesheets were inlined (0 means the head was returned unchanged). */
  inlined: number;
}

/**
 * Rewrite the part of the document up to and including `</head>`.
 *
 * `readCss` returns a stylesheet's text, or null when it cannot be read: that link is then left exactly as it was, so
 * a missing file can only cost the optimisation, never the page's styling. If the page has no `site-tier` sheet, or
 * nothing could be read, the head comes back untouched.
 */
export function inlineHead(
  head: string,
  readCss: (href: string) => string | null,
  nonce: string | null,
): InlineResult & { version: string | null } {
  const version = cssVersionOf(head);
  if (!version) return { html: head, inlined: 0, version: null };
  let inlined = 0;
  const html = head.replace(LINK_RE, (tag) => {
    const link = stylesheetLinks(tag)[0];
    if (!link || link.tag !== tag) return tag;
    const css = readCss(link.href);
    if (css === null) return tag;
    inlined++;
    // A literal `</style` in the text would end the element early.
    const safe = css.replace(/<\/style/gi, '<\\/style');
    const deferred = tag.replace(/<link\b/i, '<link media="print" data-rmh-defer=""');
    return `<style data-rmh-css="${link.href}">${safe}</style>${deferred}`;
  });
  if (inlined === 0) return { html: head, inlined: 0, version };
  const nonceAttr = nonce ? ` nonce="${nonce}"` : '';
  const script = `<script${nonceAttr} data-rmh-css-cookie>${cookieScript(version)}</script>`;
  const at = html.lastIndexOf('</head>');
  const withScript = at >= 0 ? html.slice(0, at) + script + html.slice(at) : html + script;
  return { html: withScript, inlined, version };
}

/** The CSP nonce the page's own tags carry, if any (the same one the router puts on its scripts and links). */
export function nonceOf(head: string): string | null {
  const m = /\snonce="([^"]+)"/.exec(head);
  return m ? m[1]! : null;
}
