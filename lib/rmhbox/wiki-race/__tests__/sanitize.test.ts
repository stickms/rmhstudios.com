import { describe, expect, it } from 'vitest';
import { parseWikiHtml, sanitizeWikiHtml, wikiLinkTarget } from '../sanitize';

const clean = (html: string) => sanitizeWikiHtml(parseWikiHtml(html));

describe('wikiLinkTarget', () => {
  it('accepts article links and rejects fragments, namespaces and other URLs', () => {
    expect(wikiLinkTarget('./Albert_Einstein')).toBe('Albert_Einstein');
    expect(wikiLinkTarget('./Caf%C3%A9')).toBe('Café');
    expect(wikiLinkTarget('./Foo#Bar')).toBeNull();
    expect(wikiLinkTarget('./File:X.png')).toBeNull();
    expect(wikiLinkTarget('https://evil.example/')).toBeNull();
    expect(wikiLinkTarget('javascript:alert(1)')).toBeNull();
    expect(wikiLinkTarget('./Bad%E0%A4%A')).toBeNull();
  });
});

describe('sanitizeWikiHtml', () => {
  it('rewrites internal links and neutralises every other link', () => {
    expect(clean('<a href="./Paris" title="x" onclick="evil()">Paris</a>')).toBe(
      '<a data-wiki-target="Paris" class="wiki-link">Paris</a>',
    );
    expect(clean('<a href="javascript:alert(1)">go</a>')).toBe('<span class="stripped-link">go</span>');
    expect(clean('<a href="https://example.com/">out</a>')).toBe('<span class="stripped-link">out</span>');
  });

  it('drops scripts, styles and event handlers, keeping the text of unknown tags', () => {
    expect(clean('<p onmouseover="x()">hi<script>alert(1)</script><style>p{}</style></p>')).toBe('<p>hi</p>');
    expect(clean('<center><b>kept</b></center>')).toBe('<b>kept</b>');
    expect(clean('<iframe src="//evil"></iframe><object data="x">t</object>')).toBe('t');
    expect(clean('<noscript><img src=x onerror=alert(1)></noscript>ok')).toBe('ok');
  });

  it('removes nav, footer, edit sections and reference markers with their content', () => {
    expect(clean('<nav>menu</nav><footer>f</footer>x')).toBe('x');
    expect(clean('<span class="mw-editsection">[edit]</span>x')).toBe('x');
    expect(clean('<span class="mw-ref reference">[1]</span>x')).toBe('x');
  });

  it('forces image sources to https and drops non-http ones', () => {
    expect(clean('<img src="//upload.wikimedia.org/a.png" alt="a" width="10" onerror="x()">')).toBe(
      '<img src="https://upload.wikimedia.org/a.png" alt="a" width="10">',
    );
    expect(clean('<img src="http://upload.wikimedia.org/a.png">')).toBe('<img src="https://upload.wikimedia.org/a.png">');
    expect(clean('<img src="javascript:alert(1)">')).toBe('<img>');
    expect(clean('<img src="data:image/svg+xml,<svg onload=alert(1)>">')).toBe('<img>');
  });

  it('escapes text and attribute values it emits', () => {
    expect(clean('<p>a &lt;script&gt; &amp; b</p>')).toBe('<p>a &lt;script&gt; &amp; b</p>');
    expect(clean('<img alt="&quot;><script>x</script>" src="//h/a.png">')).toBe(
      '<img alt="&quot;&gt;&lt;script&gt;x&lt;/script&gt;" src="https://h/a.png">',
    );
  });

  it('keeps table structure and spans', () => {
    expect(clean('<table><tbody><tr><td colspan="2" style="x">c</td></tr></tbody></table>')).toBe(
      '<table><tbody><tr><td colspan="2">c</td></tr></tbody></table>',
    );
  });

  it('parses inside <pre>', () => {
    expect(clean('<pre>a <a href="./B">b</a></pre>')).toBe('<pre>a <a data-wiki-target="B" class="wiki-link">b</a></pre>');
  });
});
