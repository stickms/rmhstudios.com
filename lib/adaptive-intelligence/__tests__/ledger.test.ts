import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { GENESIS, LEDGER_HASHES, LEDGER_ROWS, chainHashes, lineText } from '../ledger';

describe('the Ledger register', () => {
  it('has a recorded SHA-256 for every line, chained from the genesis hash', () => {
    expect(LEDGER_HASHES).toHaveLength(LEDGER_ROWS.length);
    let prev = GENESIS;
    LEDGER_ROWS.forEach((row, i) => {
      prev = createHash('sha256').update(lineText(prev, row)).digest('hex');
      expect(LEDGER_HASHES[i], `line ${row.no}`).toBe(prev);
    });
  });
  it('the browser path (Web Crypto) gives the same digests', async () => {
    expect(await chainHashes(LEDGER_ROWS)).toEqual([...LEDGER_HASHES]);
  });
  it('changing an early cell changes its hash and every later one, and none before it', async () => {
    const rows = LEDGER_ROWS.map((r) => ({ ...r }));
    rows[2]!.params = rows[2]!.params.replace('seed 55', 'seed 56');
    const next = await chainHashes(rows);
    next.forEach((h, i) => {
      if (i < 2) expect(h).toBe(LEDGER_HASHES[i]);
      else expect(h).not.toBe(LEDGER_HASHES[i]);
    });
  });
  it('numbers the lines 1 to 8 with unique run names', () => {
    expect(LEDGER_ROWS.map((r) => r.no)).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
    expect(new Set(LEDGER_ROWS.map((r) => r.run)).size).toBe(8);
  });
});
