/**
 * Trader bots trade as ordinary members and appear on the RMexcHange leaderboard like members (bots never announce
 * themselves). That is safe only while nothing of real value is paid from exchange results: RMexcHange has no season
 * reward yet (the spec's "badges for the top 10" is not built), and the exchange code calls no coin, badge or
 * achievement grant.
 *
 * This guard fails the day someone adds one. Whoever does must skip bot users (User.isBot) for it, and can then list
 * the file here with a pointer to that exclusion.
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOTS = ['lib/exchange', 'lib/exchange-bots', 'app/routes/api/v1/exchange', 'exchange/crates/rmx-server/src'];
const GRANTS =
  /\b(awardCoins|creditCoins|creditCoinsOn|adjustCoins|transferCoinsOn|grantAchievement|progressAchievement|craftBadge|emitAchievementUnlocked)\b/;

function files(dir: string): string[] {
  let out: string[] = [];
  let entries: string[];
  try {
    entries = readdirSync(dir);
  } catch {
    return out;
  }
  for (const e of entries) {
    const p = join(dir, e);
    if (statSync(p).isDirectory()) out = out.concat(e === '__tests__' ? [] : files(p));
    else if (/\.(ts|tsx|rs)$/.test(e)) out.push(p);
  }
  return out;
}

describe('RMexcHange pays nothing of real value, so bots on the leaderboard win nothing', () => {
  it('no exchange code grants coins, badges or achievements', () => {
    const offenders = ROOTS.flatMap(files).filter((f) => GRANTS.test(readFileSync(f, 'utf8')));
    expect(
      offenders,
      'A reward reads exchange results: skip bot users (User.isBot) for it, then update this guard.',
    ).toEqual([]);
  });
});
