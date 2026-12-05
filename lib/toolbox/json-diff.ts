/**
 * A structural comparison of two JSON values. Objects are compared by key, so key order never
 * matters; arrays are compared by position, so inserting at the front shows every later element
 * as changed (the usual trade-off of a position diff).
 */

export type ChangeKind = 'added' | 'removed' | 'changed';

export interface JsonChange {
  /** A path such as `$.users[2].name`. */
  path: string;
  kind: ChangeKind;
  before?: unknown;
  after?: unknown;
}

const isObject = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v);

const keyPath = (base: string, key: string) => (/^[A-Za-z_$][\w$]*$/.test(key) ? `${base}.${key}` : `${base}[${JSON.stringify(key)}]`);

export function diffJson(a: unknown, b: unknown, path = '$', out: JsonChange[] = []): JsonChange[] {
  if (Array.isArray(a) && Array.isArray(b)) {
    const n = Math.max(a.length, b.length);
    for (let i = 0; i < n; i++) {
      const p = `${path}[${i}]`;
      if (i >= a.length) out.push({ path: p, kind: 'added', after: b[i] });
      else if (i >= b.length) out.push({ path: p, kind: 'removed', before: a[i] });
      else diffJson(a[i], b[i], p, out);
    }
  } else if (isObject(a) && isObject(b)) {
    for (const key of Object.keys(a)) {
      const p = keyPath(path, key);
      if (!(key in b)) out.push({ path: p, kind: 'removed', before: a[key] });
      else diffJson(a[key], b[key], p, out);
    }
    for (const key of Object.keys(b)) if (!(key in a)) out.push({ path: keyPath(path, key), kind: 'added', after: b[key] });
  } else if (!Object.is(a, b)) {
    out.push({ path, kind: 'changed', before: a, after: b });
  }
  return out;
}
