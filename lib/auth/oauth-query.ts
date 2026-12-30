/**
 * The provider sends people to our pages with the app's whole request in the address, signed. The router would read that
 * address and write it again in its own way (`state=12e4` becomes a number), and the signature would no longer fit. So
 * it travels as one opaque word, `q`.
 */
export function packOAuthQuery(raw: string): string {
  const bytes = new TextEncoder().encode(raw.replace(/^\?/, ''));
  let text = '';
  for (const byte of bytes) text += String.fromCharCode(byte);
  return btoa(text).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}

export function unpackOAuthQuery(packed: string | undefined): string | null {
  if (!packed || !/^[\w-]{1,8192}$/.test(packed)) return null;
  try {
    const text = atob(packed.replaceAll('-', '+').replaceAll('_', '/'));
    return new TextDecoder('utf-8', { fatal: true }).decode(Uint8Array.from(text, (c) => c.charCodeAt(0)));
  } catch {
    return null;
  }
}

/** Parameters the provider adds when it signs. Without them it is the app's own request again. */
const ADDED = ['sig', 'exp'];

/** Where to go on after signing in: the app's request once more, now with a session. */
export function resumeAuthorizePath(raw: string): string {
  const params = new URLSearchParams(raw);
  for (const name of [...params.keys()]) if (ADDED.includes(name) || name.startsWith('ba_')) params.delete(name);
  return `/api/auth/oauth2/authorize?${params}`;
}
