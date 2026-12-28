/**
 * Provider OAuth tokens are stored encrypted, so a database dump or nightly backup holds no working provider
 * credential. lib/auth.ts is too heavy to import here (the database, every plugin), so this pins the option in its source
 * and checks, against the installed Better Auth, that the option is the one its token writer reads.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { decryptOAuthToken, setTokenUtil } from 'better-auth/oauth2';
import { describe, expect, it } from 'vitest';

type TokenCtx = Parameters<typeof setTokenUtil>[1];

describe('OAuth token encryption at rest', () => {
  it('lib/auth.ts turns on account.encryptOAuthTokens', () => {
    const src = readFileSync(join(__dirname, '..', '..', 'auth.ts'), 'utf8');
    const account = src.slice(src.indexOf('\n  account: {'), src.indexOf('\n  user: {'));
    expect(account).toMatch(/^\s*encryptOAuthTokens: true,/m);
  });

  it('Better Auth encrypts stored tokens under that option and reads legacy plaintext rows', async () => {
    const ctx = {
      options: { account: { encryptOAuthTokens: true } },
      secretConfig: 'test-secret-at-least-32-characters-long!!',
    } as unknown as TokenCtx;
    const token = 'gho_ExampleProviderAccessToken123';
    const stored = await setTokenUtil(token, ctx);
    expect(stored).not.toBe(token);
    expect(stored).not.toContain(token);
    expect(await decryptOAuthToken(stored as string, ctx)).toBe(token);
    // A row written before the switch is not hex, so it is returned as-is rather than failing to decrypt.
    expect(await decryptOAuthToken(token, ctx)).toBe(token);
  });
});
