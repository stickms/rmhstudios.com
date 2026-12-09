/**
 * Better Auth's client IP behind Cloudflare and Apache (`lib/auth/client-ip.ts`). At Node, X-Forwarded-For always
 * has at least two entries (what Cloudflare sent, then the client Apache appended), and without trusted proxies
 * Better Auth gives up on any header with more than one entry and puts every visitor in one rate-limit bucket per
 * path. With the config, the client is the hop Apache appended, whatever a client writes on the left.
 */
import { describe, expect, it } from 'vitest';
import { betterAuth } from 'better-auth';
import { memoryAdapter } from 'better-auth/adapters/memory';
import { getIP } from 'better-auth/api';
import { AUTH_IP_ADDRESS_OPTIONS } from '@/lib/auth/client-ip';

const withConfig = { advanced: { ipAddress: AUTH_IP_ADDRESS_OPTIONS } };

function forwardedFor(value: string): Request {
  return new Request('https://rmhstudios.com/api/auth/sign-in/email', { headers: { 'x-forwarded-for': value } });
}

describe('getIP with the site config', () => {
  it('takes the hop Apache appended, not what the client wrote on the left', () => {
    expect(getIP(forwardedFor('203.0.113.9, 203.0.113.9'), withConfig)).toBe('203.0.113.9');
    expect(getIP(forwardedFor('6.6.6.6, 203.0.113.9, 203.0.113.9'), withConfig)).toBe('203.0.113.9');
    expect(getIP(forwardedFor('6.6.6.6, 7.7.7.7, 198.51.100.4'), withConfig)).toBe('198.51.100.4');
  });

  it('still reads a single entry (the origin reached without Cloudflare)', () => {
    expect(getIP(forwardedFor('198.51.100.4'), withConfig)).toBe('198.51.100.4');
  });

  it('without it, a two-entry header resolves no client (the shared bucket this fixes)', () => {
    // In tests Better Auth falls back to localhost where production gets null; both are one bucket for everyone.
    expect(getIP(forwardedFor('203.0.113.9, 203.0.113.9'), {})).toBe('127.0.0.1');
    expect(getIP(forwardedFor('198.51.100.4, 198.51.100.4'), {})).toBe('127.0.0.1');
  });
});

describe('the sign-in rate limit is per client', () => {
  const auth = betterAuth({
    baseURL: 'https://rmhstudios.com',
    secret: 'test-secret-test-secret-test-secret-0123456789',
    database: memoryAdapter({ user: [], session: [], account: [], verification: [] }),
    emailAndPassword: { enabled: true },
    advanced: { ipAddress: AUTH_IP_ADDRESS_OPTIONS },
    rateLimit: {
      enabled: true,
      window: 60,
      max: 200,
      storage: 'memory',
      customRules: { '/sign-in/email': { window: 60, max: 10 } },
    },
  });

  const signIn = (forwarded: string) =>
    auth.handler(
      new Request('https://rmhstudios.com/api/auth/sign-in/email', {
        method: 'POST',
        headers: { 'content-type': 'application/json', origin: 'https://rmhstudios.com', 'x-forwarded-for': forwarded },
        body: JSON.stringify({ email: 'nobody@example.com', password: 'wrong-password' }),
      }),
    );

  it('one client spending its ten does not lock out another', async () => {
    for (let i = 0; i < 10; i++) {
      // Each with a different forged left entry: none of them escapes the client's own bucket.
      expect((await signIn(`10.0.0.${i}, 203.0.113.50, 203.0.113.50`)).status).not.toBe(429);
    }
    expect((await signIn('9.9.9.9, 203.0.113.50, 203.0.113.50')).status).toBe(429);
    expect((await signIn('203.0.113.51, 203.0.113.51')).status).not.toBe(429);
  });
});
