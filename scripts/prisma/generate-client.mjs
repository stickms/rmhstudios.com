#!/usr/bin/env node
/**
 * `prisma generate`, without the relations of `User` that no code uses.
 *
 * Every table with a user id has a relation to `User`, so `User` had 473 relation fields, and Prisma builds its query
 * inputs once per relation of the target: most of the client's memory, types and generation time were for relations
 * nothing ever queries. prisma/client-omitted-relations.txt lists them, one `Model.field` a line. Only the generated
 * client leaves them out: prisma/schema, the migrations and every foreign key stay as they are, and so does the
 * column (`post.userId`).
 *
 * A new relation is in the client by default. To use one that is listed, delete its line and run `pnpm db:generate`.
 * The types declare a listed relation as `never`, so naming it in a query is a type error, in a shared `include`
 * constant too (TypeScript does not otherwise report an unknown key there, and the query would fail at runtime).
 *
 * Plain `prisma generate` still works and writes the full client.
 *
 * Usage: node scripts/prisma/generate-client.mjs
 */
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseSchema, readSchema, sliceSchema } from './schema-slice.mjs';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
export const OMITTED_FILE = 'prisma/client-omitted-relations.txt';

/** The `Model.field` lines of the list. */
export function parseOmitted(/** @type {string} */ text) {
  return text.split('\n').map((line) => line.replace(/#.*/, '').trim()).filter(Boolean);
}

/**
 * Both sides of each listed relation, as `Model.field`: Prisma rejects a schema with half of one.
 *
 * @param {import('./schema-slice.mjs').Schema} schema
 * @param {readonly string[]} omitted
 */
export function omittedFields(schema, omitted) {
  /** @type {Set<string>} */
  const fields = new Set();
  for (const id of omitted) {
    const [model, name] = id.split('.');
    const field = schema.models.get(model)?.relations.find((relation) => relation.name === name);
    if (!field) throw new Error(`${OMITTED_FILE}: ${id} is not a relation in prisma/schema; delete the line`);
    const back = schema.models
      .get(field.type)
      ?.relations.filter((other) => other.type === model && other.relation === field.relation && other !== field);
    if (back?.length !== 1) throw new Error(`${OMITTED_FILE}: ${id} has ${back?.length ?? 0} other sides, expected one`);
    fields.add(id).add(`${field.type}.${back[0].name}`);
  }
  return fields;
}

const QUERY_TYPES =
  'Select|Include|CountOutputTypeSelect|WhereInput|WhereUniqueInput|OrderByWithRelationInput|(?:Unchecked)?(?:Create|Update)Input';

/**
 * The client's types with each omitted field declared `never` on its model's query types.
 *
 * @param {string} types
 * @param {ReadonlySet<string>} fields
 */
export function forbidInTypes(types, fields) {
  /** @type {Map<string, string[]>} */
  const byModel = new Map();
  for (const id of fields) {
    const [model, name] = id.split('.');
    byModel.set(model, [...(byModel.get(model) ?? []), name]);
  }
  const head = new RegExp(`^  export type (\\w+?)(?:${QUERY_TYPES})(?:<[^\\n]*)? = [^\\n]*\\{$`, 'gm');
  return types.replace(head, (line, model) => {
    const names = byModel.get(model);
    return names ? `${line}\n${names.map((name) => `    /** Not in the client: see ${OMITTED_FILE} */\n    ${name}?: never`).join('\n')}` : line;
  });
}

export function generateClient() {
  const schema = parseSchema(readSchema(join(ROOT, 'prisma', 'schema')));
  const fields = omittedFields(schema, parseOmitted(readFileSync(join(ROOT, OMITTED_FILE), 'utf8')));
  const dir = join(ROOT, '.cache', 'prisma-client');
  mkdirSync(dir, { recursive: true });
  const schemaFile = join(dir, 'schema.prisma');
  writeFileSync(schemaFile, sliceSchema(schema, { dropField: (model, field) => fields.has(`${model}.${field.name}`) }));

  const require = createRequire(import.meta.url);
  const cli = join(dirname(require.resolve('prisma/package.json')), 'build', 'index.js');
  const run = spawnSync(process.execPath, [cli, 'generate', '--schema', schemaFile], { cwd: ROOT, stdio: 'inherit' });
  if (run.status !== 0) return run.status ?? 1;

  const client = createRequire(require.resolve('@prisma/client/package.json')).resolve('.prisma/client/index.d.ts');
  writeFileSync(client, forbidInTypes(readFileSync(client, 'utf8'), fields));
  process.stdout.write(`Left ${fields.size / 2} relations of User that nothing queries out of the client (${OMITTED_FILE}).\n`);
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) process.exit(generateClient());
