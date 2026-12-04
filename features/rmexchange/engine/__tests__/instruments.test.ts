import { describe, expect, it } from 'vitest';
import { stockSession } from '../instruments';

// New York is UTC-5 in December.
const at = (iso: string) => Date.parse(iso);

describe('stockSession', () => {
  it('is open on a weekday between 09:30 and 16:00 New York time, closing at 16:00', () => {
    expect(stockSession(at('2026-12-07T15:00:00Z'))).toEqual({ open: true, nextChange: at('2026-12-07T21:00:00Z') });
  });

  it('is closed before the open and opens at 09:30 the same day', () => {
    expect(stockSession(at('2026-12-07T14:00:00Z'))).toEqual({ open: false, nextChange: at('2026-12-07T14:30:00Z') });
  });

  it('skips the weekend: Saturday opens on Monday', () => {
    expect(stockSession(at('2026-12-05T17:00:00Z'))).toEqual({ open: false, nextChange: at('2026-12-07T14:30:00Z') });
  });
});
