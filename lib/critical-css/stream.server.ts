/**
 * First-visit critical CSS: the server half (lib/critical-css/transform.ts has what it does and why).
 *
 * `withInlinedCriticalCss` wraps the document response the app entry (`app/server.ts`) is about to send. It is ON unless
 * `INLINE_CRITICAL_CSS=0`, and rewrites only a first visit's `<head>`: no `rmh-css` cookie for the current sheet,
 * a page that boots the app (a static document has no script to set the cookie, so it keeps its links), a 200 HTML
 * response. Everything else is returned as the very same Response object.
 *
 * The rewrite is a byte-level stream transform. It holds the stream back only until `</head>` has gone by (the head is
 * a few KB), rewrites that, and passes every later chunk through untouched, so streaming SSR is not delayed. It works
 * on bytes up to an ASCII marker, so a multi-byte character split across chunks is never decoded in the middle. On any
 * doubt (no marker within a size limit, a read error, no stylesheet found) it emits the original bytes: this can lose
 * the optimisation, never the page.
 *
 * The edge cache rule in deploy/apply-cloudflare-cache-rules.sh (the `rmh-css=` bypass, docs/critical-css.md) should be in
 * place: the two variants of an anonymous page must not share one cached copy. The origin never marks either variant shareable
 * for a request that carries the cookie, so until the rule is applied the worst case is a returning visitor being handed the
 * edge's inline copy (heavier, never wrong). Set INLINE_CRITICAL_CSS=0 to turn it off.
 */
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CSS_COOKIE, hasCachedCss, inlineHead, nonceOf, cssVersionOf } from './transform';

const HEAD_END = new TextEncoder().encode('</head>');
/** If `</head>` has not appeared within this many bytes the document is not shaped as expected: pass it through. */
const HEAD_LIMIT = 256 * 1024;

/** On unless `INLINE_CRITICAL_CSS=0` (it was opt-in until 2026-12-01; the edge cache rule it needs is in docs/critical-css.md). */
export function inlineCriticalCssEnabled(env: Record<string, string | undefined> = process.env): boolean {
  return env.INLINE_CRITICAL_CSS !== '0';
}

const cssCache = new Map<string, string | null>();
let publicDir: string | null | undefined;

/** Where the build's static files are: `.output/public` beside the server bundle (cwd is /app in the image). */
function findPublicDir(): string | null {
  if (publicDir !== undefined) return publicDir;
  const here = (() => {
    try {
      return fileURLToPath(import.meta.url);
    } catch {
      return '';
    }
  })();
  const candidates = [
    process.env.NITRO_PUBLIC_DIR,
    join(process.cwd(), '.output', 'public'),
    here ? join(here, '..', '..', 'public') : '',
    here ? join(here, '..', '..', '..', 'public') : '',
    here ? join(here, '..', '..', '..', '..', 'public') : '',
  ].filter((p): p is string => !!p);
  publicDir = candidates.find((p) => existsSync(join(p, 'assets'))) ?? null;
  return publicDir;
}

/** A stylesheet's text from the build output (`/assets/x.css`), memoized: hashed names never change content. */
export function readAssetCss(href: string): string | null {
  if (cssCache.has(href)) return cssCache.get(href) ?? null;
  let text: string | null = null;
  try {
    const dir = findPublicDir();
    // `href` was matched as /assets/<non-separator chars>.css by the transform; refuse anything that climbs.
    if (dir && !href.includes('..')) text = readFileSync(join(dir, href), 'utf8');
  } catch {
    text = null;
  }
  cssCache.set(href, text);
  return text;
}

function indexOfBytes(hay: Uint8Array, needle: Uint8Array, from = 0): number {
  outer: for (let i = Math.max(0, from); i <= hay.length - needle.length; i++) {
    for (let j = 0; j < needle.length; j++) if (hay[i + j] !== needle[j]) continue outer;
    return i;
  }
  return -1;
}

function concat(parts: Uint8Array[]): Uint8Array {
  let n = 0;
  for (const p of parts) n += p.length;
  const out = new Uint8Array(n);
  let o = 0;
  for (const p of parts) {
    out.set(p, o);
    o += p.length;
  }
  return out;
}

/**
 * The stream transform. `decide(head)` is called once, with the document up to `</head>`, and returns the rewritten head
 * or null to keep it. Exported for tests.
 */
export function headRewriter(decide: (head: string) => string | null): TransformStream<Uint8Array, Uint8Array> {
  let held: Uint8Array[] = [];
  let heldBytes = 0;
  let done = false;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return new TransformStream<Uint8Array, Uint8Array>({
    transform(chunk, controller) {
      if (done) {
        controller.enqueue(chunk);
        return;
      }
      held.push(chunk);
      heldBytes += chunk.length;
      const all = held.length === 1 ? held[0]! : concat(held);
      // The marker may straddle the previous chunk's end: search from where it could first start.
      const at = indexOfBytes(all, HEAD_END, heldBytes - chunk.length - (HEAD_END.length - 1));
      if (at < 0) {
        if (heldBytes > HEAD_LIMIT) {
          controller.enqueue(all);
          held = [];
          done = true;
        } else {
          held = [all];
        }
        return;
      }
      const end = at + HEAD_END.length;
      const headBytes = all.subarray(0, end);
      let out: Uint8Array = headBytes;
      try {
        const rewritten = decide(dec.decode(headBytes));
        if (rewritten !== null) out = enc.encode(rewritten);
      } catch {
        out = headBytes;
      }
      controller.enqueue(out);
      if (end < all.length) controller.enqueue(all.subarray(end));
      held = [];
      done = true;
    },
    flush(controller) {
      if (!done && held.length) controller.enqueue(concat(held));
    },
  });
}

/** Expires the first-visit CSS cookie. */
const CLEAR_COOKIE = `${CSS_COOKIE}=; Max-Age=0; Path=/; SameSite=Lax`;

export async function withInlinedCriticalCss(request: Request, response: Response): Promise<Response> {
  try {
    if (!inlineCriticalCssEnabled()) {
      // Switched off with cookies already out there: every holder bypasses the edge cache (anon-html-cache.ts) for as
      // long as the cookie lives, so retire it on their next page instead of leaving that for a year.
      if (!(request.headers.get('cookie') ?? '').includes(`${CSS_COOKIE}=`)) return response;
      if (!(response.headers.get('content-type') ?? '').toLowerCase().includes('text/html')) return response;
      const headers = new Headers(response.headers);
      headers.append('Set-Cookie', CLEAR_COOKIE);
      return new Response(response.body, { status: response.status, statusText: response.statusText, headers });
    }
    if (request.method !== 'GET' || response.status !== 200 || !response.body) return response;
    if (!(response.headers.get('content-type') ?? '').toLowerCase().includes('text/html')) return response;
    const cookie = request.headers.get('cookie');
    const stream = response.body.pipeThrough(
      headRewriter((head) => {
        const version = cssVersionOf(head);
        if (!version || hasCachedCss(cookie, version)) return null;
        // A static document boots no app, so nothing would set the cookie: it keeps its links (lib/static-document.ts).
        if (!/rel="modulepreload"/i.test(head)) return null;
        const r = inlineHead(head, readAssetCss, nonceOf(head));
        if (r.inlined === 0) return null;
        return r.html;
      }),
    );
    const headers = new Headers(response.headers);
    headers.delete('content-length');
    // Whether the head was rewritten is decided as the body streams, after these headers are sent: the page says so
    // itself, with `data-rmh-css` on each inlined <style>.
    return new Response(stream, { status: response.status, statusText: response.statusText, headers });
  } catch {
    return response;
  }
}
