import { describe, expect, it } from 'vitest';
import { isPatchPost, parseNewsBody } from '../news';

describe('parseNewsBody', () => {
  it('reads Steam BBCode as heads, sub-heads, list lines and paragraphs, dropping pictures and markup', () => {
    const body =
      '[p][img]{STEAM_CLAN_LOC_IMAGE}/1/a.png[/img]\nAs Halloween draws near, [i]the city[/i] gets spooky.\n\n-------------------------------\n[/p]' +
      '[h3][b]Gameplay Update[/b][/h3][p]\n[b]General:[/b]\n- Mid-Boss: Health increased by 20%\n- Bebop: Sticky Bomb &amp; more\n[/p]' +
      '[list][*]One [url=https://example.com]link[/url][*]Two[/list][p]- Unstable Rift: no resists [/p][p][/p]';
    expect(parseNewsBody(body)).toEqual([
      { kind: 'text', text: 'As Halloween draws near, the city gets spooky.' },
      { kind: 'head', text: 'Gameplay Update' },
      { kind: 'sub', text: 'General' },
      { kind: 'item', text: 'Mid-Boss: Health increased by 20%' },
      { kind: 'item', text: 'Bebop: Sticky Bomb & more' },
      { kind: 'item', text: 'One link' },
      { kind: 'item', text: 'Two' },
      { kind: 'item', text: 'Unstable Rift: no resists' },
    ]);
  });

  it('never passes HTML through and caps the number of blocks', () => {
    const blocks = parseNewsBody('[p]<script>alert(1)</script>hello[/p]');
    expect(blocks).toEqual([{ kind: 'text', text: 'alert(1)hello' }]);
    expect(parseNewsBody(Array.from({ length: 50 }, (_, i) => `[p]- line ${i}[/p]`).join(''), 10)).toHaveLength(10);
  });
});

describe('isPatchPost', () => {
  it('takes tagged patch notes and posts titled as updates, not event posts', () => {
    expect(isPatchPost({ title: 'Minor Update - 11-30-2026', tags: ['patchnotes'] })).toBe(true);
    expect(isPatchPost({ title: 'Halloween 2026 + Gameplay Update', tags: [] })).toBe(true);
    expect(isPatchPost({ title: 'Holiday Greetings from NYC', tags: [] })).toBe(false);
  });
});
