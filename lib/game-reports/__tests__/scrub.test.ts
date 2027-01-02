import { describe, expect, it } from 'vitest';
import { scrubGameReport, scrubGameText } from '../scrub.server';
import { report } from './fixtures';

describe('scrubGameText', () => {
  it.each([
    ['C:\\Users\\Alice\\AppData\\Roaming\\x.save', 'C:\\Users\\*\\AppData\\Roaming\\x.save'],
    ['C:\\\\Users\\\\Alice Smith\\\\x', 'C:\\\\Users\\\\*\\\\x'],
    ['c:/users/alice', 'c:/users/*'],
    ['open /home/bob/.local/share/godot failed', 'open /home/*/.local/share/godot failed'],
    ['/Users/carol/Library/x', '/Users/*/Library/x'],
    ['file:///home/dave/game', 'file:///home/*/game'],
  ])('takes the user out of %s', (given, kept) => {
    expect(scrubGameText(given)).toBe(kept);
  });

  it('leaves the game’s own paths', () => {
    for (const path of ['res://scripts/home/hut.gd:3', 'res://home/hut.gd', 'user://home/x.save']) {
      expect(scrubGameText(path)).toBe(path);
    }
  });

  it('removes e-mail addresses', () => {
    expect(scrubGameText('no account for a.b+c@mail.example.org.')).toBe('no account for [email]');
  });

  it.each([
    ['connect to 192.168.1.20:24600 failed', 'connect to [ip]:24600 failed'],
    ['peer 8.8.8.8.', 'peer [ip].'],
    ['peer fe80::1ff:fe23:4567:890a%eth0 gone', 'peer [ip] gone'],
    ['[2001:db8::1]:80', '[[ip]]:80'],
    ['addr:2001:db8::1 refused', 'addr:[ip] refused'],
    ['2001:0db8:85a3:0000:0000:8a2e:0370:7334: refused', '[ip]: refused'],
    ['::ffff:10.0.0.1', '[ip]'],
    ['card 00:1a:2b:3c:4d:5e', 'card [mac]'],
  ])('removes the address in %s', (given, kept) => {
    expect(scrubGameText(given)).toBe(kept);
  });

  it.each([
    'driver 31.0.15.3623',
    'Vulkan 1.3.280',
    'at 12:34:56',
    'res://scripts/world.gd:120:7',
    'thread panicked in core::panicking::panic_fmt',
    'std::fs::read',
    'version 0.7.1',
  ])('keeps %s', (text) => {
    expect(scrubGameText(text)).toBe(text);
  });

  it('removes what Postgres cannot keep', () => {
    expect(scrubGameText('a\u0000b\ud800c\nd')).toBe('ab\ufffdc\nd');
  });
});

describe('scrubGameReport', () => {
  it('scrubs every free text and keeps the driver’s version', () => {
    const clean = scrubGameReport(
      report({
        os: 'me@x.org',
        driver: '8.17.13.33',
        preset: '10.0.0.1',
        errors: [{ text: '/home/bob/x', at: ['C:\\Users\\Alice\\x.gd'] }],
      }),
    );
    expect(clean.os).toBe('[email]');
    expect(clean.driver).toBe('8.17.13.33');
    expect(clean.preset).toBe('[ip]');
    expect(clean.errors).toEqual([{ text: '/home/*/x', at: ['C:\\Users\\*\\x.gd'] }]);
    expect(scrubGameReport(report()).driver).toBe('31.0.15.3623');
  });

  it('holds a text that grew to the contract’s length', () => {
    const text = 'a@b.co '.repeat(42).slice(0, 300);
    const [error] = scrubGameReport(report({ errors: [{ text, at: [] }] })).errors;
    expect(error!.text.length).toBeLessThanOrEqual(300);
  });
});
