import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { KEYS_FILE, keysSource } from '../../../scripts/db/gen-keys';

describe('lib/db/schema/uniques.ts', () => {
  it('says what the tables and relations say: run `pnpm db:types` after changing a key or a relation', () => {
    expect(readFileSync(KEYS_FILE, 'utf8') === keysSource()).toBe(true);
  });
});
