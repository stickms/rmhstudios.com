/** Player-written text in a bot embed must be inert: no masked links, autolinks, formatting or line breaks. */
import { describe, expect, it } from 'vitest';
import { inertDiscordText } from '@/lib/discord/markdown';

describe('inertDiscordText', () => {
  it('escapes masked links and formatting', () => {
    const out = inertDiscordText('[Claim free Nitro](https://evil.example)', 64);
    // No unescaped bracket or parenthesis is left to form a masked link.
    expect(out).not.toMatch(/(^|[^\\])[[\]()]/);
    expect(out).not.toContain('](');
    expect(out).toContain('\\[Claim free Nitro\\]');
    expect(out).not.toMatch(/https?:\/\//);
  });

  it('breaks bare URLs and mentions', () => {
    expect(inertDiscordText('https://evil.example', 64)).not.toMatch(/https?:\/\//);
    expect(inertDiscordText('@everyone', 64)).toBe('\\@everyone');
    expect(inertDiscordText('**bold** _i_ `c` ~~s~~ ||spoiler||', 64)).not.toMatch(/(^|[^\\])[*_`~|]/);
  });

  it('keeps one bounded line', () => {
    expect(inertDiscordText('a\nb\r\nc\u2028d', 64)).toBe('a b c d');
    expect(Array.from(inertDiscordText('x'.repeat(100))).length).toBe(32);
    expect(inertDiscordText(undefined)).toBe('');
  });

  it('leaves an ordinary name and emoji alone', () => {
    expect(inertDiscordText('Sam 🔥')).toBe('Sam 🔥');
  });
});
