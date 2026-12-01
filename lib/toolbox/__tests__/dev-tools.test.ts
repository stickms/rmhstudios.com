import { describe, expect, it } from 'vitest';
import { decodeJwt, jwtStatus } from '@/lib/toolbox/jwt';
import { parseUrl, withParams } from '@/lib/toolbox/url-parse';
import { harmony, oklchString, oklchToRgb, parseAnyColor, rgbString, rgbToOklch, shades, hslString, toHex } from '@/lib/toolbox/color-tools';
import { parseData, writeData } from '@/lib/toolbox/data-convert';
import { formatSql, minifySql } from '@/lib/toolbox/sql';
import { HTTP_STATUS, searchStatus, statusClass } from '@/lib/toolbox/http-status';
import { formatIsoDuration, fromSeconds, isApproximate, parseIsoDuration, totalSeconds } from '@/lib/toolbox/duration';
import { ESCAPE_KINDS, escapeText, unescapeText } from '@/lib/toolbox/escape';
import { BUMP_KINDS, bumpVersion, compareVersions, maxSatisfying, parseVersion, satisfiesRange } from '@/lib/toolbox/semver-tool';
import { parseUserAgent } from '@/lib/toolbox/user-agent';
import { diffJson } from '@/lib/toolbox/json-diff';
import { base32Decode, base32Encode, hotp, otpauthUri, totp } from '@/lib/toolbox/totp';
import { buildCron, defaultChoice, fieldText } from '@/lib/toolbox/cron-build';
import { parseCron } from '@/lib/toolbox/cron';

const b64url = (o: unknown) =>
  btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(o))))
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');

describe('jwt', () => {
  const token = `${b64url({ alg: 'HS256', typ: 'JWT' })}.${b64url({ sub: '42', name: 'Ada é', exp: 2_000_000_000, iat: 1_700_000_000 })}.sig`;

  it('decodes header, payload and times', () => {
    const r = decodeJwt(`Bearer ${token}`);
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.token.algorithm).toBe('HS256');
      expect(r.token.payload).toMatchObject({ sub: '42', name: 'Ada é' });
      expect(r.token.times.expires?.getTime()).toBe(2_000_000_000_000);
      expect(r.token.signature).toBe('sig');
    }
  });

  it('classifies a token against the clock', () => {
    const times = { expires: new Date(2000), notBefore: new Date(500) };
    expect(jwtStatus(times, new Date(100))).toBe('not-yet');
    expect(jwtStatus(times, new Date(1000))).toBe('valid');
    expect(jwtStatus(times, new Date(3000))).toBe('expired');
    expect(jwtStatus({}, new Date())).toBe('no-expiry');
  });

  it('names what is wrong', () => {
    expect(decodeJwt('abc')).toEqual({ ok: false, error: 'format' });
    expect(decodeJwt('!!!.e30.x')).toEqual({ ok: false, error: 'header' });
    expect(decodeJwt(`${b64url({ a: 1 })}.bm90anNvbg.x`)).toEqual({ ok: false, error: 'payload' });
  });
});

describe('url-parse', () => {
  it('splits a URL and its query', () => {
    const r = parseUrl('https://user:p%40ss@example.com:8080/a/b?x=1&y=two%20words&x=3#top');
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.parts).toMatchObject({ protocol: 'https:', username: 'user', password: 'p@ss', hostname: 'example.com', port: '8080', pathname: '/a/b', hash: '#top' });
      expect(r.params).toEqual([{ key: 'x', value: '1' }, { key: 'y', value: 'two words' }, { key: 'x', value: '3' }]);
    }
  });

  it('assumes https for a bare host and rejects nonsense', () => {
    expect(parseUrl('example.com/path?q=1').ok).toBe(true);
    expect(parseUrl('localhost:3000/x')).toMatchObject({ ok: true, parts: { hostname: 'localhost', port: '3000' } });
    expect(parseUrl('')).toEqual({ ok: false });
    expect(parseUrl('http://')).toEqual({ ok: false });
  });

  it('rebuilds with edited params', () => {
    expect(withParams('https://e.com/p?a=1#h', [{ key: 'b', value: 'x y' }])).toBe('https://e.com/p?b=x+y#h');
    expect(withParams('https://e.com/p?a=1', [])).toBe('https://e.com/p');
  });
});

describe('color-tools', () => {
  it('round-trips through OKLCH', () => {
    for (const hex of ['#2563eb', '#ff5c7a', '#0b0d10', '#ffffff', '#808080']) {
      const rgb = parseAnyColor(hex)!;
      expect(toHex(oklchToRgb(rgbToOklch(rgb)))).toBe(hex);
    }
  });

  it('knows a reference value', () => {
    const { l, c, h } = rgbToOklch({ r: 255, g: 0, b: 0 });
    expect(l).toBeCloseTo(0.628, 2);
    expect(c).toBeCloseTo(0.2577, 2);
    expect(h).toBeCloseTo(29.2, 0);
  });

  it('formats and parses CSS colour strings', () => {
    const blue = parseAnyColor('#2563eb')!;
    expect(rgbString(blue)).toBe('rgb(37, 99, 235)');
    expect(hslString(blue)).toBe('hsl(221, 83%, 53%)');
    expect(oklchString(blue)).toMatch(/^oklch\(\d+(\.\d)?% 0\.\d+ \d+(\.\d)?\)$/);
    expect(parseAnyColor('oklch(62.8% 0.2577 29.2)')).toMatchObject({ r: 255 });
    expect(parseAnyColor('nope')).toBeNull();
  });

  it('builds palettes', () => {
    expect(harmony({ r: 255, g: 0, b: 0 }, 'complementary').map(toHex)).toEqual(['#ff0000', '#00ffff']);
    expect(harmony({ r: 255, g: 0, b: 0 }, 'triadic')).toHaveLength(3);
    const s = shades({ r: 37, g: 99, b: 235 });
    expect(s).toHaveLength(11);
    expect(rgbToOklch(s[0]!.rgb).l).toBeGreaterThan(rgbToOklch(s[10]!.rgb).l);
  });
});

describe('data-convert', () => {
  const value = { name: 'x', list: [1, 2], nested: { ok: true } };

  it('round-trips through each format', () => {
    for (const fmt of ['json', 'yaml', 'toml'] as const) {
      const w = writeData(value, fmt);
      expect(w.ok, fmt).toBe(true);
      if (w.ok) expect(parseData(w.text, fmt)).toEqual({ ok: true, value });
    }
  });

  it('reports errors and the TOML root rule', () => {
    expect(parseData('{ bad', 'json').ok).toBe(false);
    expect(parseData('a: [1', 'yaml').ok).toBe(false);
    expect(writeData([1, 2], 'toml')).toEqual({ ok: false, reason: 'toml-root' });
    expect(parseData('   ', 'json')).toEqual({ ok: true, value: null });
  });
});

describe('sql', () => {
  it('formats with keyword case', () => {
    const r = formatSql('select a,b from t where x=1', 'sql', 'upper', 2);
    expect(r).toEqual({ ok: true, text: 'SELECT\n  a,\n  b\nFROM\n  t\nWHERE\n  x = 1' });
  });

  it('minifies without touching strings or losing meaning', () => {
    const q = "SELECT  'a   b' , x -- note\n FROM  t /* c */ WHERE y = \"q  r\";";
    expect(minifySql(q)).toBe(`SELECT 'a   b',x FROM t WHERE y="q  r";`);
  });
});

describe('http-status', () => {
  it('has unique codes and findable entries', () => {
    expect(new Set(HTTP_STATUS.map((s) => s.code)).size).toBe(HTTP_STATUS.length);
    expect(searchStatus('404')[0]?.name).toBe('Not Found');
    expect(searchStatus('4xx').every((s) => s.code >= 400 && s.code < 500)).toBe(true);
    expect(searchStatus('rate limit')[0]?.code).toBe(429);
    expect(searchStatus('zzzz')).toEqual([]);
    expect(statusClass(503)).toBe('5xx');
  });
});

describe('duration', () => {
  it('parses ISO durations', () => {
    expect(parseIsoDuration('PT1H30M')).toMatchObject({ hours: 1, minutes: 30 });
    expect(parseIsoDuration('P1Y2M3DT4H5M6.5S')).toMatchObject({ years: 1, months: 2, days: 3, hours: 4, minutes: 5, seconds: 6.5 });
    expect(parseIsoDuration('P2W')).toMatchObject({ weeks: 2 });
    expect(parseIsoDuration('P')).toBeNull();
    expect(parseIsoDuration('PT')).toBeNull();
    expect(parseIsoDuration('1H')).toBeNull();
  });

  it('converts to and from seconds', () => {
    expect(totalSeconds(parseIsoDuration('PT1H30M')!)).toBe(5400);
    expect(totalSeconds(parseIsoDuration('P1D')!)).toBe(86_400);
    expect(isApproximate(parseIsoDuration('P1M')!)).toBe(true);
    expect(isApproximate(parseIsoDuration('P1D')!)).toBe(false);
    expect(formatIsoDuration(fromSeconds(93_784))).toBe('P1DT2H3M4S');
    expect(formatIsoDuration(fromSeconds(0))).toBe('PT0S');
  });
});

describe('escape', () => {
  const sample = `He said "hi" and it's a\\path\nnext\ttab`;

  it('round-trips every kind', () => {
    for (const kind of ESCAPE_KINDS) {
      const escaped = escapeText(sample, kind);
      expect(unescapeText(escaped, kind), kind).toEqual({ ok: true, text: sample });
    }
  });

  it('escapes the characters that matter', () => {
    expect(escapeText('a"b', 'json')).toBe('a\\"b');
    expect(escapeText("it's", 'sql')).toBe("it''s");
    expect(escapeText("it's", 'shell')).toBe(`'it'\\''s'`);
    expect(escapeText('a.b*c', 'regex')).toBe('a\\.b\\*c');
    expect(escapeText('a,b', 'csv')).toBe('"a,b"');
    expect(escapeText('<a & b>', 'xml')).toBe('&lt;a &amp; b&gt;');
  });

  it('reads JavaScript escapes and rejects bad ones', () => {
    expect(unescapeText('\\u00e9\\x41\\u{1F600}', 'javascript')).toEqual({ ok: true, text: 'éA😀' });
    expect(unescapeText('\\u{110000}', 'javascript')).toEqual({ ok: false });
    expect(unescapeText('bad \\q', 'json')).toEqual({ ok: false });
  });
});

describe('semver', () => {
  it('parses, compares and bumps', () => {
    expect(parseVersion('v1.2.3-beta.1+build5')).toMatchObject({ major: 1, minor: 2, patch: 3, prerelease: ['beta', 1], normalized: '1.2.3-beta.1' });
    expect(parseVersion('1.2')).toBeNull();
    expect(compareVersions('1.10.0', '1.9.0')).toBe(1);
    expect(compareVersions('1.0.0-alpha', '1.0.0')).toBe(-1);
    expect(compareVersions('x', '1.0.0')).toBeNull();
    expect(bumpVersion('1.2.3', 'minor')).toBe('1.3.0');
    expect(bumpVersion('1.2.3', 'prerelease')).toBe('1.2.4-0');
    expect(BUMP_KINDS).toContain('major');
  });

  it('checks ranges', () => {
    expect(satisfiesRange('1.4.2', '^1.2.0')).toBe(true);
    expect(satisfiesRange('2.0.0', '^1.2.0')).toBe(false);
    expect(satisfiesRange('1.2.9', '~1.2.3')).toBe(true);
    expect(satisfiesRange('1.0.0', '>=1.0.0 <2.0.0 || 3.x')).toBe(true);
    expect(satisfiesRange('1.0.0', 'not a range')).toBeNull();
    expect(maxSatisfying(['1.0.0', '1.5.0', '2.0.0'], '^1.0.0')).toBe('1.5.0');
  });
});

describe('user-agent', () => {
  it('reads the common browsers and systems', () => {
    expect(parseUserAgent('Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36')).toMatchObject({ browser: 'Chrome', browserVersion: '120.0.0.0', os: 'Windows', osVersion: '10 or 11', engine: 'Blink', device: 'desktop' });
    expect(parseUserAgent('Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Edg/120.0.2210.91')).toMatchObject({ browser: 'Edge' });
    expect(parseUserAgent('Mozilla/5.0 (iPhone; CPU iPhone OS 17_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Mobile/15E148 Safari/604.1')).toMatchObject({ browser: 'Safari', os: 'iOS', osVersion: '17.2', device: 'mobile', engine: 'WebKit' });
    expect(parseUserAgent('Mozilla/5.0 (X11; Linux x86_64; rv:121.0) Gecko/20100101 Firefox/121.0')).toMatchObject({ browser: 'Firefox', os: 'Linux', engine: 'Gecko' });
    expect(parseUserAgent('Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36')).toMatchObject({ os: 'Android', device: 'mobile' });
    expect(parseUserAgent('Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)').device).toBe('bot');
    expect(parseUserAgent('')).toMatchObject({ browser: null, os: null });
  });
});

describe('json-diff', () => {
  it('lists additions, removals and changes by path', () => {
    const changes = diffJson({ a: 1, b: { c: [1, 2], d: 'x' }, gone: true }, { a: 2, b: { c: [1, 2, 3], d: 'x' }, new: null, 'odd key': 1 });
    expect(changes).toEqual([
      { path: '$.a', kind: 'changed', before: 1, after: 2 },
      { path: '$.b.c[2]', kind: 'added', after: 3 },
      { path: '$.gone', kind: 'removed', before: true },
      { path: '$.new', kind: 'added', after: null },
      { path: '$["odd key"]', kind: 'added', after: 1 },
    ]);
  });

  it('ignores key order and finds type changes', () => {
    expect(diffJson({ a: 1, b: 2 }, { b: 2, a: 1 })).toEqual([]);
    expect(diffJson({ a: [] }, { a: {} })).toEqual([{ path: '$.a', kind: 'changed', before: [], after: {} }]);
  });
});

describe('totp', () => {
  const secret = new TextEncoder().encode('12345678901234567890');

  it('matches the RFC 6238 vectors', async () => {
    expect((await totp(secret, 59_000, { digits: 8 })).code).toBe('94287082');
    expect((await totp(secret, 1_111_111_109_000, { digits: 8 })).code).toBe('07081804');
    expect((await totp(secret, 1_234_567_890_000, { digits: 8 })).code).toBe('89005924');
  });

  it('matches the RFC 4226 vectors and reports time left', async () => {
    expect(await hotp(secret, 0)).toBe('755224');
    expect(await hotp(secret, 9)).toBe('520489');
    expect((await totp(secret, 59_000)).secondsLeft).toBe(1);
    expect((await totp(secret, 60_000)).secondsLeft).toBe(30);
  });

  it('uses the other hashes', async () => {
    const s256 = new TextEncoder().encode('12345678901234567890123456789012');
    expect((await totp(s256, 59_000, { digits: 8, algorithm: 'SHA-256' })).code).toBe('46119246');
  });

  it('reads and writes Base32', () => {
    expect(base32Encode(new TextEncoder().encode('foobar'))).toBe('MZXW6YTBOI');
    expect(new TextDecoder().decode(base32Decode('mzxw 6ytb-oi======')!)).toBe('foobar');
    expect(base32Decode('1!')).toBeNull();
    expect(base32Decode('')).toBeNull();
  });

  it('writes an otpauth link', () => {
    expect(otpauthUri('ada@example.com', 'jbsw y3dp', 'RMH')).toBe(
      'otpauth://totp/RMH:ada%40example.com?secret=JBSWY3DP&algorithm=SHA1&digits=6&period=30&issuer=RMH',
    );
  });
});

describe('cron-build', () => {
  it('writes each mode', () => {
    expect(fieldText('minute', defaultChoice('minute'))).toBe('*');
    expect(fieldText('minute', { ...defaultChoice('minute'), mode: 'step', step: 15 })).toBe('*/15');
    expect(fieldText('hour', { ...defaultChoice('hour'), mode: 'list', values: [9, 17, 9, 99] })).toBe('9,17');
    expect(fieldText('dayOfWeek', { ...defaultChoice('dayOfWeek'), mode: 'range', from: 1, to: 5 })).toBe('1-5');
  });

  it('builds an expression the cron parser accepts', () => {
    const expr = buildCron({
      minute: { ...defaultChoice('minute'), mode: 'list', values: [30] },
      hour: { ...defaultChoice('hour'), mode: 'list', values: [8] },
      dayOfMonth: defaultChoice('dayOfMonth'),
      month: defaultChoice('month'),
      dayOfWeek: { ...defaultChoice('dayOfWeek'), mode: 'range', from: 1, to: 5 },
    });
    expect(expr).toBe('30 8 * * 1-5');
    expect(parseCron(expr).ok).toBe(true);
  });
});
