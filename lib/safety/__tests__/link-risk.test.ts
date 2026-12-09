import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * S6 link warnings fail closed: a host the browser will open must be classifiable (so a DENY rule on
 * its parent applies), and every linked domain in a post is recorded, however many filler links come first.
 */

const h = vi.hoisted(() => ({
  created: [] as string[],
  rules: [] as { domain: string; kind: 'DENY' | 'ALLOW' }[],
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    seenLinkDomain: {
      createMany: vi.fn(async ({ data }: { data: { domain: string }[] }) => {
        h.created.push(...data.map((d) => d.domain));
        return { count: data.length };
      }),
      findMany: vi.fn(async () => []),
    },
    linkDomainRule: {
      findMany: vi.fn(async ({ where }: { where: { domain: { in: string[] } } }) =>
        h.rules.filter((r) => where.domain.in.includes(r.domain)),
      ),
    },
  },
}));
vi.mock('@/lib/cached.server', () => ({
  peekL1: () => undefined,
  putL1: () => {},
  invalidateCachedPrefix: async () => {},
}));

import { hostAndParents, hostOfUrl, normalizeHost } from '@/lib/safety/link-risk';
import { MAX_RECORDED_HOSTS, classifyHosts, recordLinkDomains } from '@/lib/safety/link-risk.server';

beforeEach(() => {
  h.created = [];
  h.rules = [];
});

describe('normalizeHost / hostOfUrl', () => {
  it('classifies underscore labels the browser opens', () => {
    expect(new URL('https://login_secure.evil.com/x').hostname).toBe('login_secure.evil.com');
    expect(hostOfUrl('https://login_secure.evil.com/x')).toBe('login_secure.evil.com');
    expect(hostOfUrl('https://a%5Fb.evil.com/')).toBe('a_b.evil.com');
    expect(normalizeHost('_dmarc.example.com')).toBe('_dmarc.example.com');
  });

  it('classifies bracketed IPv6 literals as themselves', () => {
    expect(hostOfUrl('http://[2001:db8::1]/login')).toBe('[2001:db8::1]');
    expect(hostAndParents('[2001:db8::1]')).toEqual(['[2001:db8::1]']);
  });

  it('keeps the existing shapes', () => {
    expect(hostOfUrl('https://www.Evil.com/x')).toBe('evil.com');
    expect(hostOfUrl('http://192.168.1.1/')).toBe('192.168.1.1');
    expect(hostOfUrl('javascript:alert(1)')).toBeNull();
    expect(hostOfUrl('http://localhost:3000/')).toBeNull();
    expect(normalizeHost('evil..com/')).toBeNull();
  });
});

describe('classifyHosts', () => {
  it('applies a parent DENY rule to an underscore subdomain', async () => {
    h.rules = [{ domain: 'evil.com', kind: 'DENY' }];
    const risk = await classifyHosts(['login_secure.evil.com']);
    expect(risk['login_secure.evil.com']).toBe('deny');
  });

  it('applies a DENY rule on an IPv6 literal', async () => {
    h.rules = [{ domain: '[2001:db8::1]', kind: 'DENY' }];
    const risk = await classifyHosts(['[2001:db8::1]']);
    expect(risk['[2001:db8::1]']).toBe('deny');
  });
});

describe('recordLinkDomains', () => {
  it('records a real domain placed after ten filler domains', async () => {
    const filler = Array.from({ length: 12 }, (_, i) => `http://f${i}.co`).join(' ');
    await recordLinkDomains(`${filler} https://login_secure.evil.com/`);
    expect(h.created).toContain('login_secure.evil.com');
    expect(h.created).toHaveLength(13);
  });

  it('still bounds what one text can record', async () => {
    const many = Array.from({ length: MAX_RECORDED_HOSTS + 10 }, (_, i) => `http://h${i}.co`).join(' ');
    await recordLinkDomains(many);
    expect(h.created).toHaveLength(MAX_RECORDED_HOSTS);
  });
});
