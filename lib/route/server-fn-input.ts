/**
 * Runtime checks for a page's server-function input (security audit, 2026-12).
 *
 * A server function is its own HTTP endpoint, and a GET one takes its input as JSON the caller wrote
 * (`/_serverFn/<id>?payload=…`). The TypeScript type on `.validator((id: string) => id)` is erased, so that validator
 * hands an object such as `{ "not": "" }` straight to the handler, and inside a database `where` an object is a filter,
 * not a value: `findFirst({ where: { id: { not: '' } } })` matches whichever row comes first. A route param is always
 * a string, so the validator says so at run time:
 *
 * ```ts
 * .validator(stringParam)                      // one param: `fetchThing({ data: params.id })`
 * .validator(stringParams('slug', 'code'))     // several: `fetchThing({ data: { slug, code } })`
 * ```
 *
 * The parameters are typed as what a call site sends, so `fetchThing({ data: 42 })` still fails to compile; the bodies
 * trust none of it. No zod: a route module's top-level imports land in the site's shared entry chunk
 * (`lib/rmhladder/server-fn-schemas.server.ts` explains), and the check is two comparisons. A validator runs only on
 * the server; a refusal throws, which the route shows as its error state. A real link never reaches it.
 */

/** The longest string a page's server function takes as a param. Ids, slugs, handles and codes are far shorter. */
export const MAX_PARAM_LENGTH = 512;

/** What a refused input throws. The message names no field and echoes nothing the caller sent. */
export class ServerFnInputError extends TypeError {
  constructor() {
    super('Invalid server function input');
    this.name = 'ServerFnInputError';
  }
}

/** A single string param, at most `MAX_PARAM_LENGTH` long. Anything else (an object, an array, a number) throws. */
export function stringParam(input: string): string {
  if (typeof input !== 'string' || input.length > MAX_PARAM_LENGTH) throw new ServerFnInputError();
  return input;
}

/** An optional string param: `undefined` stays `undefined`; anything else must pass `stringParam`. */
export function optionalStringParam(input: string | undefined): string | undefined {
  return input === undefined ? undefined : stringParam(input);
}

/** A plain object's own fields, for a validator that reads several. Anything that is not a plain object throws. */
export function objectInput(input: unknown): Record<string, unknown> {
  if (typeof input !== 'object' || input === null || Array.isArray(input)) throw new ServerFnInputError();
  return input as Record<string, unknown>;
}

/**
 * A validator for an object whose fields are all string params. The result holds exactly the named fields (anything
 * else the caller sent is dropped), each checked by `stringParam`.
 */
export function stringParams<const K extends string>(
  ...keys: K[]
): (input: { [P in K]: string }) => { [P in K]: string } {
  return (input) => {
    const fields = objectInput(input);
    const out = {} as { [P in K]: string };
    for (const key of keys) out[key] = stringParam(fields[key] as string);
    return out;
  };
}
