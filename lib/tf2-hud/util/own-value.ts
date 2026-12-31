/**
 * What a table has under a name from a file. A plain lookup also finds what every object has: a HUD that names a font
 * `constructor` would get a function.
 */
export const ownValue = <T>(table: Readonly<Record<string, T>>, key: string): T | undefined =>
  Object.hasOwn(table, key) ? table[key] : undefined;
