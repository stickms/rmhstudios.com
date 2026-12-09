import { describe, expect, it } from 'vitest';
import { isVibeHandoffFor } from '@/lib/rmhvibe/vibe-handoff';

/** /v/new starts a paid, publishing build only on the /create dock's hand-off, never on URL params alone. */

const search = { prompt: 'a pastel weather page', model: 'kimi-k2-turbo', kind: 'page' } as const;

describe('isVibeHandoffFor', () => {
  it('accepts the hand-off the dock writes for the same build', () => {
    expect(isVibeHandoffFor({ ...search }, search)).toBe(true);
    expect(isVibeHandoffFor({ ...search, prompt: '  a pastel weather page ' }, { ...search, prompt: 'a pastel weather page  ' })).toBe(true);
  });

  it('refuses a bare link: no state at all', () => {
    expect(isVibeHandoffFor(undefined, search)).toBe(false);
    expect(isVibeHandoffFor(null, search)).toBe(false);
    expect(isVibeHandoffFor('a pastel weather page', search)).toBe(false);
    expect(isVibeHandoffFor({}, search)).toBe(false);
  });

  it('refuses a hand-off for a different build', () => {
    expect(isVibeHandoffFor({ ...search, prompt: 'something else' }, search)).toBe(false);
    expect(isVibeHandoffFor({ ...search, model: 'kimi-k2' }, search)).toBe(false);
    expect(isVibeHandoffFor({ ...search, kind: 'widget' }, search)).toBe(false);
  });

  it('refuses an empty prompt', () => {
    expect(isVibeHandoffFor({ ...search, prompt: '' }, { ...search, prompt: '   ' })).toBe(false);
  });
});
