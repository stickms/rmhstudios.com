// @vitest-environment node
/** `?showcase=1` asks for the showcase editor (the Rust profile page's "Start your showcase"). */
import { describe, expect, it } from 'vitest';
import { withoutShowcaseAsk } from '../ProfileShowcase';

describe('?showcase=1', () => {
  it('is taken out of the address it opened the editor from', () => {
    expect(withoutShowcaseAsk('https://x/u/ada?tab=likes&showcase=1#t')).toBe('https://x/u/ada?tab=likes#t');
    expect(withoutShowcaseAsk('https://x/u/ada')).toBeNull();
    expect(withoutShowcaseAsk('https://x/u/ada?showcase=0')).toBeNull();
  });
});
