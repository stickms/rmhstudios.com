/**
 * The client address every rate limit and the developer API's key allowlist read (`getClientIp`), and the key a
 * rate limit counts against (`rateLimitKey`).
 *
 * - `CF-Connecting-IP` is believed only when the hop Apache appended to X-Forwarded-For is a Cloudflare edge. A
 *   request that reached Apache without Cloudflare keeps whatever header it forged, so the header alone never
 *   decides the address.
 * - IPv6 is counted per /64 (one host can hold the whole block), IPv4-mapped IPv6 as plain IPv4, and a scoped limit
 *   is the subject alone, never `subject:address`.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { getClientIp, rateLimitKey, withRateLimit } from '@/lib/rate-limit';
import { rateLimitAddress } from '@/lib/api/ip-allowlist';
import { CLOUDFLARE_RANGES } from '@/lib/api/cloudflare-ranges';

const req = (headers: Record<string, string>) => new Request('https://rmhstudios.com/api/x', { headers });

describe('getClientIp', () => {
  it('ignores a forged CF-Connecting-IP when the proxy hop is not a Cloudflare edge', () => {
    expect(getClientIp(req({ 'cf-connecting-ip': '203.0.113.9', 'x-forwarded-for': '198.51.100.4' }))).toBe(
      '198.51.100.4',
    );
    // A client-supplied X-Forwarded-For prefix is never read either: only the hop Apache appended.
    expect(
      getClientIp(req({ 'cf-connecting-ip': '1.2.3.4', 'x-forwarded-for': '1.2.3.4, 104.16.0.1, 198.51.100.4' })),
    ).toBe('198.51.100.4');
  });

  it('believes CF-Connecting-IP when the hop is a Cloudflare edge (mod_remoteip not resolving it)', () => {
    expect(getClientIp(req({ 'cf-connecting-ip': '203.0.113.9', 'x-forwarded-for': '203.0.113.9, 162.158.1.2' }))).toBe(
      '203.0.113.9',
    );
    expect(
      getClientIp(req({ 'cf-connecting-ip': '2001:db8::9', 'x-forwarded-for': '2001:db8::9, 2606:4700:10::1' })),
    ).toBe('2001:db8::9');
  });

  it('reads the hop when mod_remoteip already resolved the client and removed the header', () => {
    expect(getClientIp(req({ 'x-forwarded-for': '203.0.113.9, 203.0.113.9' }))).toBe('203.0.113.9');
  });

  it('falls back to CF-Connecting-IP, then X-Real-IP, only with no proxy hop at all', () => {
    expect(getClientIp(req({ 'cf-connecting-ip': '203.0.113.9' }))).toBe('203.0.113.9');
    expect(getClientIp(req({ 'x-real-ip': '203.0.113.10' }))).toBe('203.0.113.10');
    expect(getClientIp(req({}))).toBe('127.0.0.1');
  });

  it('keeps the same Cloudflare ranges as the Apache vhost', () => {
    const conf = readFileSync(join(process.cwd(), 'deploy/apache/rmhstudios.conf'), 'utf8');
    const vhost = [...conf.matchAll(/^\s*RemoteIPTrustedProxy\s+(\S+)/gm)].map((m) => m[1]);
    expect(vhost.length).toBeGreaterThan(0);
    expect([...CLOUDFLARE_RANGES].sort()).toEqual([...vhost].sort());
  });
});

describe('rateLimitAddress and rateLimitKey', () => {
  it('groups IPv6 to its /64 and folds IPv4-mapped addresses', () => {
    expect(rateLimitAddress('2001:db8:1:2:aaaa::1')).toBe('2001:db8:1:2::/64');
    expect(rateLimitAddress('2001:db8:1:2:ffff:ffff:ffff:ffff')).toBe('2001:db8:1:2::/64');
    expect(rateLimitAddress('2001:db8:1:3::1')).toBe('2001:db8:1:3::/64');
    expect(rateLimitAddress('::ffff:203.0.113.7')).toBe('203.0.113.7');
    expect(rateLimitAddress(' 203.0.113.7 ')).toBe('203.0.113.7');
    expect(rateLimitAddress('unknown')).toBe('unknown');
  });

  it('keys a scope on the subject alone, whatever the address', () => {
    const a = req({ 'cf-connecting-ip': '203.0.113.1' });
    const b = req({ 'cf-connecting-ip': '2001:db8:9::1' });
    expect(rateLimitKey(a, 'user_1')).toBe('u:user_1');
    expect(rateLimitKey(b, 'user_1')).toBe('u:user_1');
    expect(rateLimitKey(b)).toBe('2001:db8:9:0::/64');
  });

  it('shares one bucket across a /64, and one across addresses for a scoped member', () => {
    const drain = (ip: string, prefix: string, scope?: string) => {
      let blocked: Response | null = null;
      for (let i = 0; i < 60 && !blocked; i++) {
        blocked = withRateLimit(req({ 'cf-connecting-ip': ip }), 'write', { limit: 1, prefix, scope });
      }
      return blocked;
    };
    const prefix = `v6-${Math.random()}`;
    expect(drain('2001:db8:5:6::1', prefix)).toBeInstanceOf(Response);
    expect(
      withRateLimit(req({ 'cf-connecting-ip': '2001:db8:5:6::beef' }), 'write', { limit: 1, prefix }),
    ).toBeInstanceOf(Response);
    expect(withRateLimit(req({ 'cf-connecting-ip': '2001:db8:5:7::1' }), 'write', { limit: 1, prefix })).toBeNull();

    const scoped = `scope-${Math.random()}`;
    expect(drain('198.51.100.1', scoped, 'member_1')).toBeInstanceOf(Response);
    expect(
      withRateLimit(req({ 'cf-connecting-ip': '198.51.100.2' }), 'write', {
        limit: 1,
        prefix: scoped,
        scope: 'member_1',
      }),
    ).toBeInstanceOf(Response);
  });
});
