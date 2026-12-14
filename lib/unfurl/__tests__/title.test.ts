import { describe, expect, it } from 'vitest';
import { tidyLinkTitle, titleFromUrl } from '@/lib/unfurl/title';

describe('tidyLinkTitle', () => {
  it('drops the site name from either end', () => {
    expect(tidyLinkTitle('GitHub · Change is constant. GitHub keeps you ahead. · GitHub', 'GitHub', 'github.com')).toBe(
      'Change is constant. GitHub keeps you ahead.',
    );
    expect(tidyLinkTitle('How we ship | The Verge', 'The Verge', 'www.theverge.com')).toBe('How we ship');
    expect(tidyLinkTitle('Order books - rmhstudios', null, 'rmhstudios.com')).toBe('Order books');
  });

  it('keeps a title that is only the name, or that does not repeat it', () => {
    expect(tidyLinkTitle('GitHub', 'GitHub', 'github.com')).toBe('GitHub');
    expect(tidyLinkTitle('A - B - C', 'Example', 'example.com')).toBe('A - B - C');
    expect(tidyLinkTitle('Rust: the book', null, null)).toBe('Rust: the book');
  });
});

describe('titleFromUrl', () => {
  it('unslugs the last path segment and drops a trailing id', () => {
    expect(titleFromUrl('https://rmhstudios.com/news/nothing-ear-note-review-0ic54tl')).toBe('Nothing ear note review');
    expect(titleFromUrl('https://example.com/docs/getting_started.html')).toBe('Getting started');
    expect(titleFromUrl('https://example.com/2024/annual%20report/')).toBe('Annual report');
  });

  it('says nothing for a front page or an opaque id', () => {
    expect(titleFromUrl('https://example.com/')).toBeNull();
    expect(titleFromUrl('https://youtu.be/dQw4w9WgXcQ')).toBeNull();
    expect(titleFromUrl('not a url')).toBeNull();
  });
});
