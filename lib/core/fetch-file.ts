/**
 * `fetch` for a static file a screen cannot do without (a texture, a manifest): a refusal that passes with time,
 * which is the site's own rate limit (429), a server restarting (502, 503, 504) or a dropped connection, is
 * asked again instead of leaving a hole in the picture. Any other answer comes back as it is.
 */

const PASSING = new Set([429, 502, 503, 504]);
const ATTEMPTS = 5;
/** A limit's window is a minute; no wait is longer. */
const LONGEST = 60_000;

/** How long to wait before the next try: what the server says (`Retry-After`, seconds), else 0.5 s, 1 s, 2 s, 4 s. */
export function retryDelay(attempt: number, retryAfter: string | null): number {
  const said = retryAfter === null ? NaN : Number(retryAfter) * 1000;
  return Math.min(LONGEST, Number.isFinite(said) && said > 0 ? said : 500 * 2 ** attempt);
}

const sleep = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

export async function fetchFile(url: string, wait: (ms: number) => Promise<void> = sleep): Promise<Response> {
  for (let attempt = 0; ; attempt++) {
    const last = attempt === ATTEMPTS - 1;
    let after: string | null = null;
    try {
      const res = await fetch(url);
      if (last || !PASSING.has(res.status)) return res;
      after = res.headers.get('retry-after');
    } catch (e) {
      if (last) throw e;
    }
    // Many files are refused at once: spread out, they are not all refused again.
    await wait(retryDelay(attempt, after) * (1 + Math.random() * 0.25));
  }
}
