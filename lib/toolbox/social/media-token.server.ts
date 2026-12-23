/**
 * Signed media addresses for the downloader. The media endpoint streams whatever a token names, so only this server may
 * write one: the token is the file's address with an HMAC, good for an hour. Without it the endpoint would be an open
 * proxy to the platforms' file servers. Nothing is stored, so any web process can answer for a token another one made.
 */
import { createHmac, timingSafeEqual } from 'node:crypto';

export const MEDIA_TOKEN_MS = 60 * 60 * 1000;

export interface MediaRef {
  url: string;
  /** The cookie TikTok's file servers ask for, from the same page the address came from. */
  cookie?: string | undefined;
}

function sign(payload: string): string {
  const secret = process.env.BETTER_AUTH_SECRET;
  if (!secret) throw new Error('BETTER_AUTH_SECRET is required to sign media tokens');
  // The prefix keeps a signature made for something else from passing here.
  return createHmac('sha256', secret).update(`toolbox-media.v1.${payload}`).digest('base64url');
}

export function signMedia(ref: MediaRef, now = Date.now()): string {
  const payload = Buffer.from(JSON.stringify([ref.url, now + MEDIA_TOKEN_MS, ref.cookie ?? ''])).toString('base64url');
  return `${payload}.${sign(payload)}`;
}

export function readMediaToken(token: string, now = Date.now()): MediaRef | 'bad' | 'expired' {
  const dot = token.indexOf('.');
  if (dot < 1) return 'bad';
  const payload = token.slice(0, dot);
  const given = Buffer.from(token.slice(dot + 1));
  const wanted = Buffer.from(sign(payload));
  if (given.length !== wanted.length || !timingSafeEqual(given, wanted)) return 'bad';
  const [url, expires, cookie] = JSON.parse(Buffer.from(payload, 'base64url').toString('utf8')) as [string, number, string];
  if (now > expires) return 'expired';
  return { url, cookie: cookie || undefined };
}
