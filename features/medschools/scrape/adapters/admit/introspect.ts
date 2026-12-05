/**
 * Reads Admit's GraphQL introspection reply for the profile type: which fields exist, and which of them the owner can
 * put in `MEDSCHOOLS_ADMIT_PROFILE_FIELDS`. Pure. A field is configurable only when it is a plain scalar or enum, is not
 * already read, and its name is not identifying (`parseProfileFields` is the one rule). The owner reviews this list
 * before turning anything on: the profile query must never name a field Admit does not have.
 */
import { isSensitiveField, parseProfileFields } from './profile-fields';

export interface ProfileFieldInfo {
  name: string;
  /** The named type with list and non-null wrappers removed, e.g. `Float`. */
  type: string;
  /** `SCALAR`, `ENUM`, `OBJECT`, ... of that named type. */
  kind: string;
  keep: boolean;
  /** What the worker reads without an owner: configurable and not a sensitive category. */
  auto: boolean;
  /** Why a field cannot be configured, or is not picked automatically; null when it is picked. */
  reason: string | null;
}

export interface ProfileIntrospection {
  typeName: string | null;
  fields: ProfileFieldInfo[];
}

interface TypeRef {
  kind?: string;
  name?: string | null;
  ofType?: TypeRef | null;
}

const unwrap = (t: TypeRef | null | undefined): { name: string | null; kind: string | null } => {
  let cur = t ?? null;
  while (cur && (cur.kind === 'NON_NULL' || cur.kind === 'LIST') && cur.ofType) cur = cur.ofType;
  return { name: cur?.name ?? null, kind: cur?.kind ?? null };
};

const ALREADY_READ = new Set(['md_phd', 'history']);
const EMPTY: ProfileIntrospection = { typeName: null, fields: [] };

/** `data` is the GraphQL `data` object of `{ __schema { queryType { fields } types { name kind fields } } }`. */
export function parseIntrospection(data: unknown): ProfileIntrospection {
  const schema = (data as { __schema?: { queryType?: { fields?: unknown }; types?: unknown } } | null)?.__schema;
  if (!schema || !Array.isArray(schema.queryType?.fields) || !Array.isArray(schema.types)) return EMPTY;
  const query = (schema.queryType.fields as Array<{ name?: string; type?: TypeRef }>).find(
    (f) => f.name === 'getCycleTrackProfileByUserId',
  );
  const typeName = unwrap(query?.type).name;
  if (!typeName) return EMPTY;
  const type = (
    schema.types as Array<{ name?: string; fields?: Array<{ name?: string; type?: TypeRef }> | null }>
  ).find((t) => t.name === typeName);
  if (!type || !Array.isArray(type.fields)) return EMPTY;
  const fields = type.fields.flatMap((f): ProfileFieldInfo[] => {
    if (typeof f.name !== 'string') return [];
    const t = unwrap(f.type);
    const plain = t.kind === 'SCALAR' || t.kind === 'ENUM';
    let reason: string | null = null;
    if (ALREADY_READ.has(f.name)) reason = 'already read by the profile query';
    else if (parseProfileFields(f.name).length === 0) reason = 'identifying or sensitive name: never read';
    else if (!plain) reason = 'object or list type: needs a sub-selection, not supported';
    const keep = reason === null;
    const sensitive = keep && isSensitiveField(f.name);
    return [
      {
        name: f.name,
        type: t.name ?? '',
        kind: t.kind ?? '',
        keep,
        auto: keep && !sensitive,
        reason: sensitive ? 'sensitive category: captured only if you list it by hand' : reason,
      },
    ];
  });
  return { typeName, fields: fields.sort((a, b) => (a.name < b.name ? -1 : 1)) };
}
