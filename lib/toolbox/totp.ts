/**
 * One-time passcodes, RFC 4226 (HMAC-based) and RFC 6238 (time-based), with the Web Crypto API.
 * The secret is read and used in the page; nothing is sent anywhere.
 */

export type TotpAlgorithm = 'SHA-1' | 'SHA-256' | 'SHA-512';

const B32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';

/** Decode Base32, ignoring spaces, dashes, case and `=` padding. Null for any other character. */
export function base32Decode(input: string): Uint8Array | null {
  const clean = input.toUpperCase().replace(/[\s=-]/g, '');
  if (clean === '') return null;
  let bits = 0;
  let value = 0;
  const out: number[] = [];
  for (const ch of clean) {
    const idx = B32.indexOf(ch);
    if (idx < 0) return null;
    value = (value << 5) | idx;
    bits += 5;
    if (bits >= 8) {
      out.push((value >>> (bits - 8)) & 0xff);
      bits -= 8;
    }
  }
  return Uint8Array.from(out);
}

export function base32Encode(bytes: Uint8Array): string {
  let bits = 0;
  let value = 0;
  let out = '';
  for (const byte of bytes) {
    value = (value << 8) | byte;
    bits += 8;
    while (bits >= 5) {
      out += B32[(value >>> (bits - 5)) & 31];
      bits -= 5;
    }
  }
  if (bits > 0) out += B32[(value << (5 - bits)) & 31];
  return out;
}

export function randomSecret(byteLength = 20): string {
  return base32Encode(crypto.getRandomValues(new Uint8Array(byteLength)));
}

export async function hotp(secret: Uint8Array, counter: number, digits = 6, algorithm: TotpAlgorithm = 'SHA-1'): Promise<string> {
  const message = new ArrayBuffer(8);
  const view = new DataView(message);
  view.setUint32(0, Math.floor(counter / 2 ** 32));
  view.setUint32(4, counter >>> 0);
  const key = await crypto.subtle.importKey('raw', secret as BufferSource, { name: 'HMAC', hash: algorithm }, false, ['sign']);
  const mac = new Uint8Array(await crypto.subtle.sign('HMAC', key, message));
  const offset = (mac[mac.length - 1] as number) & 0x0f;
  const binary =
    (((mac[offset] as number) & 0x7f) << 24) |
    (((mac[offset + 1] as number) & 0xff) << 16) |
    (((mac[offset + 2] as number) & 0xff) << 8) |
    ((mac[offset + 3] as number) & 0xff);
  return String(binary % 10 ** digits).padStart(digits, '0');
}

export async function totp(
  secret: Uint8Array,
  timeMs: number,
  { step = 30, digits = 6, algorithm = 'SHA-1' as TotpAlgorithm } = {},
): Promise<{ code: string; secondsLeft: number }> {
  const seconds = Math.floor(timeMs / 1000);
  const code = await hotp(secret, Math.floor(seconds / step), digits, algorithm);
  return { code, secondsLeft: step - (seconds % step) };
}

/** The `otpauth://` link an authenticator app imports from a QR code. */
export function otpauthUri(label: string, secret: string, issuer: string, { digits = 6, step = 30, algorithm = 'SHA-1' as TotpAlgorithm } = {}): string {
  const name = issuer ? `${encodeURIComponent(issuer)}:${encodeURIComponent(label)}` : encodeURIComponent(label);
  const params = new URLSearchParams({ secret: secret.replace(/[\s=-]/g, '').toUpperCase(), algorithm: algorithm.replace('-', ''), digits: String(digits), period: String(step) });
  if (issuer) params.set('issuer', issuer);
  return `otpauth://totp/${name}?${params.toString()}`;
}
