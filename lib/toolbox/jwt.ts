/**
 * Read a JSON Web Token without verifying it. The header and payload are base64url-encoded JSON
 * that anyone can read, so this only decodes; it cannot say whether a signature is genuine.
 */

export type JwtError = 'format' | 'header' | 'payload';

export interface JwtTimes {
  /** `exp`, `iat` and `nbf` as dates, when present and numeric. */
  expires?: Date;
  issued?: Date;
  notBefore?: Date;
}

export type JwtStatus = 'expired' | 'not-yet' | 'valid' | 'no-expiry';

export interface JwtDecoded {
  header: Record<string, unknown>;
  payload: Record<string, unknown>;
  signature: string;
  algorithm: string | null;
  times: JwtTimes;
}

export type JwtResult = { ok: true; token: JwtDecoded } | { ok: false; error: JwtError };

function fromBase64Url(part: string): string | null {
  if (!/^[A-Za-z0-9_-]*$/.test(part)) return null;
  const padded = part.replace(/-/g, '+').replace(/_/g, '/').padEnd(Math.ceil(part.length / 4) * 4, '=');
  try {
    const binary = atob(padded);
    return new TextDecoder('utf-8', { fatal: true }).decode(Uint8Array.from(binary, (c) => c.charCodeAt(0)));
  } catch {
    return null;
  }
}

function parseObject(part: string): Record<string, unknown> | null {
  const text = fromBase64Url(part);
  if (text === null) return null;
  try {
    const value: unknown = JSON.parse(text);
    return value !== null && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

const asDate = (value: unknown): Date | undefined =>
  typeof value === 'number' && Number.isFinite(value) ? new Date(value * 1000) : undefined;

export function decodeJwt(input: string): JwtResult {
  const token = input.trim().replace(/^bearer\s+/i, '');
  const parts = token.split('.');
  if (parts.length !== 3 && !(parts.length === 2 && token.length > 0)) return { ok: false, error: 'format' };
  const header = parseObject(parts[0] as string);
  if (!header) return { ok: false, error: 'header' };
  const payload = parseObject(parts[1] as string);
  if (!payload) return { ok: false, error: 'payload' };
  const times: JwtTimes = {};
  const exp = asDate(payload.exp);
  const iat = asDate(payload.iat);
  const nbf = asDate(payload.nbf);
  if (exp) times.expires = exp;
  if (iat) times.issued = iat;
  if (nbf) times.notBefore = nbf;
  return {
    ok: true,
    token: {
      header,
      payload,
      signature: parts[2] ?? '',
      algorithm: typeof header.alg === 'string' ? header.alg : null,
      times,
    },
  };
}

export function jwtStatus(times: JwtTimes, now: Date): JwtStatus {
  if (times.notBefore && now < times.notBefore) return 'not-yet';
  if (!times.expires) return 'no-expiry';
  return now >= times.expires ? 'expired' : 'valid';
}
