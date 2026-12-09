import { describe, it, expect } from 'vitest';
import { cliCallbackProblem, parseCliCallback } from '@/lib/rmhcode/callback';

describe('parseCliCallback', () => {
  it('accepts the http loopback URL the CLI builds', () => {
    expect(parseCliCallback('http://127.0.0.1:54321')?.toString()).toBe('http://127.0.0.1:54321/');
    expect(parseCliCallback('HTTP://LOCALHOST:1234/cb')?.toString()).toBe('http://localhost:1234/cb');
    expect(parseCliCallback('http://[::1]:8080/')).not.toBeNull();
  });

  it('rejects script and other non-http schemes even when the host is localhost', () => {
    for (const cb of [
      'javascript://localhost/%0aalert(1)//',
      'javascript://127.0.0.1/%0aalert(1)//',
      'JavaScript://localhost:1234/%0aalert(1)//',
      'data://localhost/',
      'vbscript://127.0.0.1/',
      'https://localhost:1234',
      'file://localhost/etc/passwd',
    ]) {
      expect(parseCliCallback(cb), cb).toBeNull();
    }
  });

  it('rejects non-loopback hosts, missing ports, credentials and fragments', () => {
    for (const cb of [
      'https://evil.com',
      'http://evil.com:1234/',
      'http://localhost.evil.com:1/',
      'http://127.0.0.1.evil.com:80/',
      'http://127.0.0.1/',
      'http://localhost',
      'http://127.0.0.1:80/',
      'http://user:pw@127.0.0.1:1234/',
      'http://user@localhost:1234/',
      'http://127.0.0.1:1234/#frag',
    ]) {
      expect(parseCliCallback(cb), cb).toBeNull();
    }
  });

  it('rejects unparseable and non-string input', () => {
    expect(parseCliCallback('')).toBeNull();
    expect(parseCliCallback('not a url')).toBeNull();
    expect(parseCliCallback(1234)).toBeNull();
    expect(parseCliCallback(undefined)).toBeNull();
    expect(parseCliCallback({ toString: () => 'http://127.0.0.1:1234' })).toBeNull();
  });

  it('returns a fresh URL whose query can carry the token without changing scheme or host', () => {
    const url = parseCliCallback('http://127.0.0.1:5555');
    expect(url).not.toBeNull();
    url!.searchParams.set('token', 'abc');
    url!.searchParams.set('session', 'x//\n');
    expect(url!.protocol).toBe('http:');
    expect(url!.host).toBe('127.0.0.1:5555');
  });
});

describe('cliCallbackProblem', () => {
  it('names why the page refuses a callback', () => {
    expect(cliCallbackProblem('http://127.0.0.1:1')).toBeNull();
    expect(cliCallbackProblem('javascript://localhost/x')).toBe('not-loopback');
    expect(cliCallbackProblem('http://127.0.0.1:1/#frag')).toBe('not-loopback');
    expect(cliCallbackProblem('nope')).toBe('unparseable');
  });
});
