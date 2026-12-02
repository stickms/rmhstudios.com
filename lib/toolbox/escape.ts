/** Escape and unescape text for the places it ends up inside quotes. */

export type EscapeKind = 'json' | 'javascript' | 'regex' | 'sql' | 'shell' | 'csv' | 'xml';
export const ESCAPE_KINDS: readonly EscapeKind[] = ['json', 'javascript', 'regex', 'sql', 'shell', 'csv', 'xml'];

export type UnescapeResult = { ok: true; text: string } | { ok: false };

const JS_ESCAPES: Record<string, string> = { n: '\n', r: '\r', t: '\t', b: '\b', f: '\f', v: '\v', '0': '\0', "'": "'", '"': '"', '\\': '\\', '`': '`' };

function unescapeJs(text: string): UnescapeResult {
  let bad = false;
  const out = text.replace(/\\(?:u\{([0-9a-fA-F]+)\}|u([0-9a-fA-F]{4})|x([0-9a-fA-F]{2})|([\s\S]))/g, (whole, braced, u4, x2, ch: string) => {
    const hex = braced ?? u4 ?? x2;
    if (hex !== undefined) {
      const cp = Number.parseInt(hex, 16);
      if (cp > 0x10ffff) {
        bad = true;
        return whole;
      }
      return String.fromCodePoint(cp);
    }
    return JS_ESCAPES[ch] ?? ch;
  });
  return bad ? { ok: false } : { ok: true, text: out };
}

export function escapeText(text: string, kind: EscapeKind): string {
  switch (kind) {
    case 'json':
      return JSON.stringify(text).slice(1, -1);
    case 'javascript':
      return text
        .replace(/\\/g, '\\\\')
        .replace(/'/g, "\\'")
        .replace(/"/g, '\\"')
        .replace(/`/g, '\\`')
        .replace(/\n/g, '\\n')
        .replace(/\r/g, '\\r')
        .replace(/\t/g, '\\t')
        .replace(/\u2028/g, '\\u2028')
        .replace(/\u2029/g, '\\u2029');
    case 'regex':
      return text.replace(/[.*+?^${}()|[\]\\/-]/g, '\\$&');
    case 'sql':
      return text.replace(/'/g, "''");
    case 'shell':
      return `'${text.replace(/'/g, `'\\''`)}'`;
    case 'csv':
      return /[",\r\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
    case 'xml':
      return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&apos;');
  }
}

export function unescapeText(text: string, kind: EscapeKind): UnescapeResult {
  switch (kind) {
    case 'json':
      try {
        const value: unknown = JSON.parse(`"${text.replace(/\r?\n/g, '\\n')}"`);
        return typeof value === 'string' ? { ok: true, text: value } : { ok: false };
      } catch {
        return { ok: false };
      }
    case 'javascript':
      return unescapeJs(text);
    case 'regex':
      return { ok: true, text: text.replace(/\\([\s\S])/g, '$1') };
    case 'sql':
      return { ok: true, text: text.replace(/''/g, "'") };
    case 'shell': {
      const m = /^'([\s\S]*)'$/.exec(text.trim());
      return m ? { ok: true, text: (m[1] as string).replace(/'\\''/g, "'") } : { ok: true, text: text.replace(/\\([\s\S])/g, '$1') };
    }
    case 'csv': {
      const m = /^"([\s\S]*)"$/.exec(text);
      return { ok: true, text: m ? (m[1] as string).replace(/""/g, '"') : text };
    }
    case 'xml':
      return {
        ok: true,
        text: text.replace(/&(amp|lt|gt|quot|apos|#\d+|#x[0-9a-fA-F]+);/g, (whole, body: string) => {
          if (body.startsWith('#x')) return String.fromCodePoint(Number.parseInt(body.slice(2), 16));
          if (body.startsWith('#')) return String.fromCodePoint(Number(body.slice(1)));
          return { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }[body] ?? whole;
        }),
      };
  }
}
