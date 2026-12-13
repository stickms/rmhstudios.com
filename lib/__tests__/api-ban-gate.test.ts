import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { apiSources } from '@/lib/api/route-sources';

/**
 * ─────────── a write that reads its own session still meets the site-ban gate ───────────
 *
 * A site ban ends the member's sessions, but signing in again is allowed (the standing page,
 * the strike appeal), so the ban is enforced on writes: `defineHandler` refuses a non-GET
 * request from a banned, non-admin member with 403 `ACCOUNT_SUSPENDED` (step 1a in
 * `lib/api/handler.server.ts`). That gate only sees the session the wrapper read. A handler
 * that reads it itself (a legacy route file with no wrapper, or `auth: 'none'` plus a manual
 * `auth.api.getSession`, both still in the backlog of `api-handler-adoption.test.ts`) never
 * reaches it: a banned account kept unlocking posts with coins, accepting wagers, joining
 * tournaments, buying from the shop and editing events through exactly those routes.
 *
 * The rule, a source scan over every API handler source: a file that calls
 * `auth.api.getSession` and declares a write method (POST, PUT, PATCH, DELETE) calls
 * `refuseIfBanned(request, session.user)` from `@/lib/api/handler.server` (the gate as one
 * call), or the older per-route `getActiveBan` check. Moving the handler onto the wrapper
 * (and off `getSession`) takes the file out of scope altogether, which is the better fix.
 */

const ROOT = process.cwd();

/**
 * Files the rule would flag that need no gate, each with its reason. Same contract as the
 * adoption backlog: an entry may be removed, never added for a real write, and the staleness
 * test below fails once an entry no longer matches the rule.
 */
const EXEMPT: Readonly<Record<string, string>> = {
  // Its own `getSession` is in the GET (generating a puzzle); the POST rides the wrapper's gate.
  'features/doctrine/api/doctrine.puzzles.replay.server.ts': 'own session read is the GET only',
  // Its own `getSession` is in the GET (search); the POST is a defineHandler with the gate.
  'app/routes/api/homes/listings.ts': 'own session read is the GET only',
  // The signed-in tab's heartbeat and unread badge: a banned member still reads their notices.
  'app/routes/api/pulse.ts': 'read-mostly heartbeat a banned member still needs',
  // A view beacon an anonymous caller may send too: refusing the banned changes nothing.
  'app/routes/api/user-builds/$id/view.ts': 'anonymous-capable view beacon',
};

const WRITE_METHOD = /\b(POST|PUT|PATCH|DELETE)\s*:/;
const READS_OWN_SESSION = /auth\.api\.getSession/;
const HAS_GATE = /\brefuseIfBanned\(|\bgetActiveBan\(/;

const SOURCES = apiSources(ROOT)
  .filter((s) => s.file !== 'app/routes/api/$.ts')
  .map((s) => ({ file: s.file, src: readFileSync(join(ROOT, s.file), 'utf8') }));

const inScope = (src: string): boolean => READS_OWN_SESSION.test(src) && WRITE_METHOD.test(src);

describe('writes that read their own session meet the site-ban gate', () => {
  it('scans the API sources at all', () => {
    expect(SOURCES.length).toBeGreaterThan(400);
    // The routes that motivated the rule are in scope, so a broken pattern cannot pass vacuously.
    const unlock = SOURCES.find((s) => s.file === 'app/routes/api/rmharks/$id/unlock.ts');
    expect(unlock && inScope(unlock.src)).toBe(true);
  });

  it('every such file calls refuseIfBanned (or getActiveBan)', () => {
    const offenders = SOURCES.filter((s) => inScope(s.src) && !HAS_GATE.test(s.src) && !(s.file in EXEMPT)).map(
      (s) => s.file,
    );
    expect(
      offenders,
      `\nWrite handlers that read the session themselves and skip the site-ban gate:\n${offenders
        .map((f) => `  ${f}`)
        .join('\n')}\n\nRight after the session check, add:\n` +
        '    const suspended = refuseIfBanned(request, session.user);\n' +
        '    if (suspended) return suspended;\n' +
        "  (import { refuseIfBanned } from '@/lib/api/handler.server'), or move the handler onto defineHandler.\n",
    ).toEqual([]);
  });

  it('exempts only files that still match the rule', () => {
    const byFile = new Map(SOURCES.map((s) => [s.file, s.src]));
    const stale = Object.keys(EXEMPT).filter((f) => {
      const src = byFile.get(f);
      return src === undefined || !inScope(src) || HAS_GATE.test(src);
    });
    expect(stale, 'Drop these from EXEMPT: they are gone, out of scope, or now gated.').toEqual([]);
  });
});
