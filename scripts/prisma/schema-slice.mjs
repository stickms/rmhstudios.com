/**
 * Cuts the Prisma schema down to the part a generated client needs.
 *
 * Why: a Prisma client costs memory in proportion to its schema, not to the queries it runs. The query compiler and the
 * runtime data model load every model, and each model's nested-write inputs are built once per relation of its target,
 * so `User`, with ~470 relation fields, makes the cost quadratic. The full client is about 345 MB of RSS per process.
 *
 * Only the GENERATED CLIENT is sliced. `prisma/schema` stays the whole truth: migrations, `migrate diff` and the
 * database read it, and a relation left out here keeps its foreign key.
 *
 * Plain JavaScript with no dependency: the Docker stages run it before the application source is copied.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/**
 * @typedef {{ name: string, type: string, line: string, relation: string | null }} Field a field whose type is a model
 * @typedef {{ name: string, body: string, relations: Field[] }} Model
 * @typedef {{ header: string, models: Map<string, Model>, enums: Map<string, string> }} Schema
 */

/** The accessor Prisma puts on the client: the model name with its first letter in lower case. */
export const accessorOf = (/** @type {string} */ model) => model[0].toLowerCase() + model.slice(1);

/** Reads every `.prisma` file under `dir`, in a stable order, as one string. */
export function readSchema(/** @type {string} */ dir) {
  return readdirSync(dir, { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('.prisma'))
    .sort()
    .map((file) => readFileSync(join(dir, file), 'utf8'))
    .join('\n');
}

/** @returns {Schema} */
export function parseSchema(/** @type {string} */ source) {
  /** @type {Map<string, Model>} */
  const models = new Map();
  /** @type {Map<string, string>} */
  const enums = new Map();
  const blocks = [...source.matchAll(/^(model|enum) (\w+) \{\r?\n([\s\S]*?)^\}/gm)];
  for (const [, kind, name, body] of blocks) {
    if (kind === 'enum') enums.set(name, body);
    else models.set(name, { name, body, relations: [] });
  }
  for (const model of models.values()) {
    for (const line of model.body.split('\n')) {
      const field = /^\s+(\w+)\s+(\w+)(?:\[\]|\?)?(?=\s|$)/.exec(line);
      if (!field || !models.has(field[2])) continue;
      const named = /@relation\(\s*(?:name:\s*)?"([^"]+)"/.exec(line) ?? /@relation\([^)]*\bname:\s*"([^"]+)"/.exec(line);
      model.relations.push({ name: field[1], type: field[2], line, relation: named?.[1] ?? null });
    }
  }
  const declared = [...source.matchAll(/^model \w+ \{/gm)].length;
  if (declared !== models.size) throw new Error(`schema-slice read ${models.size} of ${declared} models`);
  const header = [...source.matchAll(/^(?:generator|datasource) \w+ \{\r?\n[\s\S]*?^\}/gm)].map(([block]) => block).join('\n\n');
  return { header, models, enums };
}

/**
 * The models a bundle can reach, on the generous side: a model counts when its accessor is read as a property anywhere
 * (`tx.user`, `db["user"]`), whatever the receiver, and a relation counts when its name appears as an object key
 * (`include: { members: … }`). A model too many costs a little memory; one too few would fail a query at runtime.
 *
 * @returns {Set<string>}
 */
export function modelsReachedBy(/** @type {string} */ code, /** @type {Schema} */ schema) {
  const members = new Set();
  for (const [, dot, quoted] of code.matchAll(/\.\s*(\w+)\b|\[\s*["'](\w+)["']\s*\]/g)) members.add(dot ?? quoted);
  // `const { user } = prisma` and `include: { members }` reach a name without a dot or a colon.
  const keys = new Set();
  for (const [, key] of code.matchAll(/(\w+)["']?\s*:/g)) keys.add(key);
  for (const [, list] of code.matchAll(/\{([\w\s,$]+)\}/g)) for (const [name] of list.matchAll(/\w+/g)) keys.add(name);

  const reached = new Set(
    [...schema.models.keys()].filter((name) => members.has(accessorOf(name))),
  );
  // A Set iterates over what is added during the walk, so this follows nested relations to the end.
  for (const name of reached) {
    for (const field of schema.models.get(name)?.relations ?? []) if (keys.has(field.name)) reached.add(field.type);
  }
  return reached;
}

/**
 * The schema with only `keep`'s models, and without the relation fields `dropField` rejects. Every scalar column stays,
 * a dropped relation's foreign-key column included.
 *
 * @param {Schema} schema
 * @param {{ keep?: ReadonlySet<string>, dropField?: (model: string, field: Field) => boolean, header?: string }} [options]
 */
export function sliceSchema(schema, { keep, dropField, header } = {}) {
  const out = [header ?? schema.header];
  for (const model of schema.models.values()) {
    if (keep && !keep.has(model.name)) continue;
    const dropped = new Set(
      model.relations
        .filter((field) => (keep && !keep.has(field.type)) || dropField?.(model.name, field))
        .map((field) => field.line),
    );
    const body = model.body.split('\n').filter((line) => !dropped.has(line)).join('\n');
    out.push(`model ${model.name} {\n${body}}`);
  }
  for (const [name, body] of schema.enums) out.push(`enum ${name} {\n${body}}`);
  return `${out.join('\n\n')}\n`;
}
