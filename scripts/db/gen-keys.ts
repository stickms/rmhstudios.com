/**
 * Writes `lib/db/schema/uniques.ts`, the two facts about the schema that Drizzle's table types do not carry: each
 * table's unique keys, and the column a relation fills in on its children. Run `pnpm db:types` after changing either
 * in `lib/db/schema`; a test fails when the file is behind (lib/db/__tests__/schema-keys.test.ts).
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { modelNames, modelOf } from '../../lib/db/query/meta';

export const KEYS_FILE = join(import.meta.dirname, '../../lib/db/schema/uniques.ts');

const quoted = (fields: string[], separator: string): string => fields.map((f) => `'${f}'`).join(separator);

export function keysSource(): string {
  const uniques: string[] = [];
  const children: string[] = [];
  for (const name of modelNames().sort()) {
    const model = modelOf(name);
    uniques.push(
      `  ${name}: {`,
      ...model.uniques.map((key) => `    ${key.join('_')}: [${quoted(key, ', ')}];`),
      '  };',
    );
    const held = [...model.relations.values()].filter((relation) => !relation.owns);
    if (held.length)
      children.push(`  ${name}: {`, ...held.map((one) => `    ${one.name}: ${quoted(one.to, ' | ')};`), '  };');
  }
  return `// Written by scripts/db/gen-keys.ts (\`pnpm db:types\`). Do not edit.
/** Each table's unique keys: the name a \`where\` uses for it, and its fields. */
export interface Uniques {
${uniques.join('\n')}
}

/** For each relation whose key the other table holds, the fields of that key: a nested create fills them in. */
export interface ChildKeys {
${children.join('\n')}
}
`;
}

if (process.argv[1] === import.meta.filename) writeFileSync(KEYS_FILE, keysSource());
