import { describe, expect, it } from 'vitest';
import { packOAuthQuery, resumeAuthorizePath, unpackOAuthQuery } from '@/lib/auth/oauth-query';

const RAW =
  '?response_type=code&client_id=industrial-messiah&redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2Fcallback&state=12e4&scope=openid+profile&exp=1&ba_iat=2&ba_param=scope&sig=ab%2Bc%3D';

describe('the request of an app on its way through our pages', () => {
  it('comes out exactly as it went in, since it is signed', () => {
    expect(unpackOAuthQuery(packOAuthQuery(RAW))).toBe(RAW.slice(1));
    expect(packOAuthQuery(RAW)).toMatch(/^[\w-]+$/);
    expect(unpackOAuthQuery(packOAuthQuery('?state=ü%20漢'))).toBe('state=ü%20漢');
  });

  it('is nothing when it is not one', () => {
    for (const bad of [undefined, '', '%', 'a b', '=']) expect(unpackOAuthQuery(bad)).toBeNull();
  });

  it('starts over after signing in without what the provider had added', () => {
    const path = new URL(resumeAuthorizePath(RAW), 'https://rmhstudios.com');
    expect(path.pathname).toBe('/api/auth/oauth2/authorize');
    expect([...path.searchParams.keys()]).toEqual(['response_type', 'client_id', 'redirect_uri', 'state', 'scope']);
    expect(path.searchParams.get('state')).toBe('12e4');
  });
});
