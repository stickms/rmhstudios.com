/**
 * The decision to serve a Log as a static article (lib/blog/static-article.ts). Each condition protects something the island
 * or the edge cache cannot provide, so each has a case: a request that fails ANY of them must get the app.
 */
import { describe, expect, it } from 'vitest';
import { decideStaticArticle, type StaticArticleRequest } from '../static-article';

const ok: StaticArticleRequest = {
  enabled: true,
  cookie: null,
  saveData: null,
  locale: 'en',
  defaultLocale: 'en',
  adsConfigured: false,
};
const post = { announcement: false, status: 'published' };

describe('decideStaticArticle', () => {
  it('serves an anonymous, default-language, ad-free request for a published Log', () => {
    expect(decideStaticArticle(ok, post)).toBe(true);
    expect(decideStaticArticle({ ...ok, cookie: 'theme=dark; other=1' }, post)).toBe(true);
    expect(decideStaticArticle({ ...ok, saveData: 'off' }, post)).toBe(true);
  });

  it('is off unless switched on', () => {
    expect(decideStaticArticle({ ...ok, enabled: false }, post)).toBe(false);
  });

  it('never for a request with a cookie that changes the render', () => {
    for (const c of [
      'better-auth.session_token=abc',
      '__Secure-better-auth.session_token=abc',
      'rmh-lang=fr',
      'rmh-fonts=inter.same.dm-mono',
      'rmh-data-saver=on',
      'a=1; rmh-css=Zz9',
    ]) {
      expect(decideStaticArticle({ ...ok, cookie: c }, post), c).toBe(false);
    }
  });

  it('never for a data-saver request or another language', () => {
    expect(decideStaticArticle({ ...ok, saveData: 'on' }, post)).toBe(false);
    expect(decideStaticArticle({ ...ok, saveData: ' ON ' }, post)).toBe(false);
    expect(decideStaticArticle({ ...ok, locale: 'fr' }, post)).toBe(false);
  });

  it('never when ads are configured: turning ads on must turn this off by itself', () => {
    expect(decideStaticArticle({ ...ok, adsConfigured: true }, post)).toBe(false);
  });

  it('never for an announcement, a draft, a scheduled Log or a linked passage', () => {
    expect(decideStaticArticle(ok, { announcement: true, status: 'published' })).toBe(false);
    expect(decideStaticArticle(ok, { announcement: false, status: 'draft' })).toBe(false);
    expect(decideStaticArticle(ok, { announcement: false, status: 'scheduled' })).toBe(false);
    expect(decideStaticArticle(ok, post, { p: 'abc123' })).toBe(false);
    expect(decideStaticArticle(ok, post, {})).toBe(true);
  });
});
