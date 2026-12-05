/**
 * QR codes: payload builders for the usual cases (Wi-Fi, contact, email, phone), and the module
 * matrix with a choice of error correction. Text is sent as UTF-8 bytes, which is what phone
 * cameras expect, so accents and emoji survive.
 */

import qrcode from 'qrcode-generator';

export type ErrorLevel = 'L' | 'M' | 'Q' | 'H';

const utf8 = new TextEncoder();

/** The bytes of `text` as a string of char codes 0 to 255, which is what the encoder reads as bytes. */
const asBytes = (text: string) => String.fromCharCode(...utf8.encode(text));

export type QrResult = { ok: true; matrix: boolean[][] } | { ok: false; reason: 'empty' | 'too-long' };

export function qrMatrix(text: string, level: ErrorLevel): QrResult {
  if (text === '') return { ok: false, reason: 'empty' };
  try {
    const qr = qrcode(0, level);
    qr.addData(asBytes(text), 'Byte');
    qr.make();
    const n = qr.getModuleCount();
    const matrix = Array.from({ length: n }, (_, r) => Array.from({ length: n }, (_, c) => qr.isDark(r, c)));
    return { ok: true, matrix };
  } catch {
    return { ok: false, reason: 'too-long' };
  }
}

/** One path of horizontal runs, so even a large code is a few kilobytes. */
export function qrPath(matrix: boolean[][], margin: number): { d: string; size: number } {
  const n = matrix.length;
  let d = '';
  for (let r = 0; r < n; r++) {
    const row = matrix[r] as boolean[];
    let c = 0;
    while (c < n) {
      if (!row[c]) {
        c++;
        continue;
      }
      let run = 1;
      while (c + run < n && row[c + run]) run++;
      d += `M${c + margin} ${r + margin}h${run}v1h-${run}z`;
      c += run;
    }
  }
  return { d, size: n + margin * 2 };
}

export function qrSvgString(matrix: boolean[][], margin: number, pixels: number): string {
  const { d, size } = qrPath(matrix, margin);
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" width="${pixels}" height="${pixels}" shape-rendering="crispEdges">` +
    `<rect width="${size}" height="${size}" fill="#ffffff"/><path d="${d}" fill="#000000"/></svg>`
  );
}

/** Escape the characters the Wi-Fi and vCard formats reserve. */
const escapeWifi = (s: string) => s.replace(/([\\;,:"])/g, '\\$1');
const escapeVcard = (s: string) => s.replace(/\\/g, '\\\\').replace(/\r?\n/g, '\\n').replace(/([;,])/g, '\\$1');

export type WifiSecurity = 'WPA' | 'WEP' | 'nopass';

export function wifiPayload(ssid: string, password: string, security: WifiSecurity, hidden: boolean): string {
  const pass = security === 'nopass' ? '' : `P:${escapeWifi(password)};`;
  return `WIFI:T:${security};S:${escapeWifi(ssid)};${pass}${hidden ? 'H:true;' : ''};`;
}

export interface Contact {
  name: string;
  phone: string;
  email: string;
  organization: string;
  url: string;
}

export function vcardPayload(c: Contact): string {
  const lines = ['BEGIN:VCARD', 'VERSION:3.0', `FN:${escapeVcard(c.name)}`];
  if (c.organization) lines.push(`ORG:${escapeVcard(c.organization)}`);
  if (c.phone) lines.push(`TEL:${c.phone.replace(/[^\d+*#]/g, '')}`);
  if (c.email) lines.push(`EMAIL:${escapeVcard(c.email)}`);
  if (c.url) lines.push(`URL:${c.url}`);
  lines.push('END:VCARD');
  return lines.join('\n');
}

export function emailPayload(to: string, subject: string, body: string): string {
  const params = [subject && `subject=${encodeURIComponent(subject)}`, body && `body=${encodeURIComponent(body)}`].filter(Boolean).join('&');
  return `mailto:${to}${params ? `?${params}` : ''}`;
}

export const phonePayload = (number: string): string => `tel:${number.replace(/[^\d+*#]/g, '')}`;
