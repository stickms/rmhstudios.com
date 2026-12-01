// @vitest-environment node
/**
 * The data block the reading island hydrates from (components/reading/island-data.ts). It rides inside a
 * `<script type="application/json">` in the page, so a post's text must never be able to end that element, and what the
 * island reads back must be exactly what the server wrote.
 */
import { describe, expect, it } from 'vitest';
import { pickArticlePost, readReadingIslandData, serializeReadingIslandData } from '../island-data';

const SEPARATORS = String.fromCharCode(0x2028) + String.fromCharCode(0x2029);

describe('reading island data', () => {
  it('keeps only the fields the article reads', () => {
    const post = pickArticlePost({
      title: 'T',
      date: '2026-11-20',
      content: 'Body',
      image: '/x.png',
      tags: ['a', 'b'],
      announcement: false,
      business: 'rmh-studios',
      status: 'published',
      description: 'not needed',
      publishAt: new Date(),
      secret: 'nope',
    });
    expect(Object.keys(post).sort()).toEqual(
      ['announcement', 'business', 'content', 'date', 'image', 'status', 'tags', 'title'].sort(),
    );
  });

  it('is safe inside a script element and reads back exactly', () => {
    const data = {
      slug: 's',
      post: pickArticlePost({
        title: 'A </script><script>alert(1)</script> title',
        date: 'd',
        content: `line one${SEPARATORS}line two <!-- <script> -->`,
        tags: ['x'],
      }),
    };
    const json = serializeReadingIslandData(data);
    expect(json).not.toContain('</script');
    expect(json).not.toContain('<');
    expect(json).not.toContain(String.fromCharCode(0x2028));
    expect(json).not.toContain(String.fromCharCode(0x2029));
    const doc = { getElementById: () => ({ textContent: json }) } as unknown as Document;
    expect(readReadingIslandData(doc)).toEqual(data);
  });

  it('answers null, never throws, when the block is missing or damaged', () => {
    expect(readReadingIslandData({ getElementById: () => null } as unknown as Document)).toBeNull();
    expect(
      readReadingIslandData({ getElementById: () => ({ textContent: '{not json' }) } as unknown as Document),
    ).toBeNull();
  });
});
