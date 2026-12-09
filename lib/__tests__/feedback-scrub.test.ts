/**
 * Client error reports keep the page URL (`lib/client-errors.ts` -> `/api/client-error` -> logs and the admin error
 * inbox). Several pages carry a credential in the URL, a reset token in the query or an invite code or share token in
 * the path, so the URL is cut to origin and path and those segments are replaced before it is sent or stored.
 */
import { describe, expect, it } from 'vitest';

import { scrubReportedUrl } from '@/lib/feedback-scrub';

describe('scrubReportedUrl', () => {
  it('drops the query string and fragment', () => {
    expect(scrubReportedUrl('https://rmhstudios.com/reset-password?token=abc123')).toBe(
      'https://rmhstudios.com/reset-password',
    );
    expect(scrubReportedUrl('https://rmhstudios.com/login?code=x&state=y#frag')).toBe('https://rmhstudios.com/login');
  });

  it.each([
    ['https://rmhstudios.com/tf2/hud-editor/s/T0K3N#frag', 'https://rmhstudios.com/tf2/hud-editor/s/:token'],
    ['https://rmhstudios.com/rmhmusic/r/abcdef', 'https://rmhstudios.com/rmhmusic/r/:token'],
    ['https://rmhstudios.com/c/secret-club/invite/CODE123', 'https://rmhstudios.com/c/secret-club/invite/:code'],
    ['https://rmhstudios.com/groups/join/XYZ', 'https://rmhstudios.com/groups/join/:code'],
    ['https://rmhstudios.com/controller/4821', 'https://rmhstudios.com/controller/:code'],
    ['https://rmhstudios.com/marathon/share1', 'https://rmhstudios.com/marathon/:shareId'],
    [
      'https://rmhstudios.com/api/auth/reset-password/tok?callbackURL=/x',
      'https://rmhstudios.com/api/auth/reset-password/:token',
    ],
    ['https://rmhstudios.com//C/club/Invite/CODE', 'https://rmhstudios.com/C/club/Invite/:code'],
  ])('replaces the credential in %s', (raw, scrubbed) => {
    expect(scrubReportedUrl(raw)).toBe(scrubbed);
  });

  it('keeps ordinary paths, ids included, for debugging', () => {
    expect(scrubReportedUrl('https://rmhstudios.com/u/alice')).toBe('https://rmhstudios.com/u/alice');
    expect(scrubReportedUrl('https://rmhstudios.com/post/clxv0000000000000000abcd')).toBe(
      'https://rmhstudios.com/post/clxv0000000000000000abcd',
    );
  });

  it('accepts a bare path and refuses anything that is not http(s)', () => {
    expect(scrubReportedUrl('/groups/join/XYZ?ref=1')).toBe('https://rmhstudios.com/groups/join/:code');
    expect(scrubReportedUrl('javascript:alert(1)')).toBe('');
    expect(scrubReportedUrl('http://[')).toBe('');
  });
});
