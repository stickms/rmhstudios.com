import { describe, expect, it, vi } from 'vitest';

vi.mock('sharp', () => ({ default: vi.fn() }));
vi.mock('@/lib/storage/s3.server', () => ({ putObject: vi.fn() }));

import { wrapLegacyVibeHtml } from '@/lib/rmhvibe/vibe-bundle.server';
import { thumbnailPagePolicy } from '@/lib/rmhvibe/vibe-screenshot.server';

/**
 * A legacy single-HTML vibe is the model's own document. Its CSP used to go after the first `<head` the text
 * contained, which could be a `<header>` or a `<head>` inside a comment, leaving the page with no policy. The policy
 * now comes first, before anything the model wrote, where the parser can only put it in the real <head>.
 */
const CSP = "default-src 'none'; connect-src https://esm.sh";
const META = `<meta http-equiv="Content-Security-Policy" content="${CSP}">`;
const PREFIX = `<!doctype html>\n<head>\n<meta charset="UTF-8">\n${META}\n`;

describe('wrapLegacyVibeHtml', () => {
  it('puts the policy first for a page whose only "<head" is a <header>', () => {
    const out = wrapLegacyVibeHtml('<html><body><header>Hi</header><script>1</script></body></html>', CSP);
    expect(out.startsWith(PREFIX)).toBe(true);
    expect(out.indexOf(META)).toBeLessThan(out.indexOf('<header>'));
  });

  it('puts the policy first when the model hides a <head> in a comment', () => {
    const page =
      '<!doctype html><html><!--<head>--><head><title>x</title></head><body><script>1</script></body></html>';
    const out = wrapLegacyVibeHtml(page, CSP);
    expect(out.startsWith(PREFIX)).toBe(true);
    // Nothing of the model's comes before our policy, and its own doctype is gone (ours is the document's).
    expect(out.indexOf(META)).toBeLessThan(out.indexOf('<!--<head>-->'));
    expect(out.match(/<!doctype/gi)).toHaveLength(1);
  });

  it("drops the model's own CSP meta so only ours applies", () => {
    const page = `<html><head><meta http-equiv="content-security-policy" content="default-src *"></head><body></body></html>`;
    const out = wrapLegacyVibeHtml(page, CSP);
    expect(out.match(/http-equiv="?content-security-policy/gi)).toHaveLength(1);
    expect(out).not.toContain('default-src *');
  });

  it('carries the storage shim ahead of the model markup', () => {
    const out = wrapLegacyVibeHtml('<html><body><p>x</p></body></html>', CSP);
    const shim = out.indexOf('<script>');
    expect(shim).toBeGreaterThan(out.indexOf(META));
    expect(shim).toBeLessThan(out.indexOf('<html>'));
  });
});

describe('thumbnailPagePolicy', () => {
  const policy = thumbnailPagePolicy('https://rmhstudios.com');
  const directive = (name: string) =>
    policy
      .split(';')
      .map((d) => d.trim())
      .find((d) => d.startsWith(`${name} `));

  it('sandboxes the page without a same-origin grant', () => {
    expect(directive('sandbox')).toBe('sandbox allow-scripts');
  });

  it('lets connections reach only the renderer allowlist (no ws:, no internal hosts)', () => {
    expect(directive('connect-src')).toBe('connect-src https://esm.sh https://cdn.jsdelivr.net https://rmhstudios.com');
    expect(directive('default-src')).toBe("default-src 'none'");
    expect(policy).not.toMatch(/\bws:|\bwss:|'self'|\*/);
  });
});
