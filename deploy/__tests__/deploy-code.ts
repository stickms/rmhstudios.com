import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const root = resolve(import.meta.dirname, '../..');

/** deploy.sh and every stage it loads (deploy/stages/*.sh), as one text. */
export function deployCode(): string {
  const stages = readdirSync(resolve(root, 'deploy/stages')).filter((name) => name.endsWith('.sh'));
  return ['deploy.sh', ...stages.map((name) => `deploy/stages/${name}`)]
    .map((path) => readFileSync(resolve(root, path), 'utf8'))
    .join('\n');
}
