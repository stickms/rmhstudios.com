import { describe, expect, it } from 'vitest';
import { THEME_EXCLUDED_EXCEPTIONS, THEME_EXCLUDED_ROUTES } from '../theme-routes';
import { isAppRoute } from '../route';

describe('the list of titles is a page of the site', () => {
  const app = (path: string) => isAppRoute(path, THEME_EXCLUDED_ROUTES, THEME_EXCLUDED_EXCEPTIONS);
  it('claims that one address and leaves each title to the app tier', () => {
    expect(app('/games')).toBe(false);
    expect(app('/games/hearthworks')).toBe(true);
    expect(app('/games/store')).toBe(true);
  });
});
