import { describe, expect, it } from 'vitest';
import { parseToolPins, toggleToolPin } from '@/lib/toolbox/pins';

describe('Toolbox pins', () => {
  it('reads known slugs in order without repeats, and anything else as no pins', () => {
    expect(parseToolPins(['json', 'nope', 'convert', 'json', 3])).toEqual(['json', 'convert']);
    expect(parseToolPins('json')).toEqual([]);
    // A pin on a tool that was folded into another moves to that tool, once.
    expect(parseToolPins(['image', 'json'])).toEqual(['compress', 'json']);
    expect(parseToolPins(['compress', 'image'])).toEqual(['compress']);
    expect(parseToolPins(null)).toEqual([]);
  });

  it('adds a pin at the end and takes a pinned one out', () => {
    expect(toggleToolPin(['json'], 'convert')).toEqual(['json', 'convert']);
    expect(toggleToolPin(['json', 'convert'], 'json')).toEqual(['convert']);
    expect(toggleToolPin(['json'], 'not-a-tool')).toEqual(['json']);
  });
});
