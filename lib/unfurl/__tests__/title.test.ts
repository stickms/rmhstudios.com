import { describe, expect, it } from 'vitest';
import { tidyLinkTitle } from '@/lib/unfurl/title';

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
