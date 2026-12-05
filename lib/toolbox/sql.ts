/** Format and minify SQL. Formatting is the `sql-formatter` package's. */

import { format } from 'sql-formatter';

export type SqlDialect = 'sql' | 'postgresql' | 'mysql' | 'mariadb' | 'sqlite' | 'transactsql' | 'bigquery';
export const SQL_DIALECTS: readonly SqlDialect[] = ['sql', 'postgresql', 'mysql', 'mariadb', 'sqlite', 'transactsql', 'bigquery'];

export type KeywordCase = 'upper' | 'lower' | 'preserve';

export type SqlResult = { ok: true; text: string } | { ok: false; message: string };

export function formatSql(text: string, dialect: SqlDialect, keywordCase: KeywordCase, indent: number): SqlResult {
  if (text.trim() === '') return { ok: true, text: '' };
  try {
    return { ok: true, text: format(text, { language: dialect, keywordCase, tabWidth: indent, linesBetweenQueries: 1 }) };
  } catch (err) {
    return { ok: false, message: err instanceof Error ? (err.message.split('\n')[0] ?? 'Error') : String(err) };
  }
}

/** Collapse whitespace and drop comments, leaving quoted strings and identifiers untouched. */
export function minifySql(text: string): string {
  const PUNCT = '(),;=<>';
  let out = '';
  let pendingSpace = false;
  const emit = (piece: string) => {
    if (pendingSpace && out !== '' && !PUNCT.includes(out[out.length - 1] as string) && !PUNCT.includes(piece[0] as string)) out += ' ';
    pendingSpace = false;
    out += piece;
  };
  let i = 0;
  const n = text.length;
  while (i < n) {
    const c = text[i] as string;
    const next = text[i + 1];
    if (c === "'" || c === '"' || c === '`') {
      let j = i + 1;
      while (j < n) {
        if (text[j] === c) {
          if (text[j + 1] === c) j += 2;
          else break;
        } else j++;
      }
      emit(text.slice(i, j + 1));
      i = j + 1;
    } else if (c === '-' && next === '-') {
      while (i < n && text[i] !== '\n') i++;
      pendingSpace = true;
    } else if (c === '/' && next === '*') {
      const end = text.indexOf('*/', i + 2);
      i = end < 0 ? n : end + 2;
      pendingSpace = true;
    } else if (/\s/.test(c)) {
      pendingSpace = true;
      i++;
    } else {
      emit(c);
      i++;
    }
  }
  return out;
}
