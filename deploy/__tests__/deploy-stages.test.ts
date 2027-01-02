import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { deployCode } from './deploy-code';

const root = resolve(import.meta.dirname, '../..');
const main = readFileSync(resolve(root, 'deploy.sh'), 'utf8');

describe('deploy/stages', () => {
  it('has every file loaded by deploy.sh before the checkout moves', () => {
    const list = /for _stage_file in ([\s\S]*?); do/.exec(main)?.[1] ?? '';
    const loaded = list.split(/[\s\\]+/).filter(Boolean);
    const files = readdirSync(resolve(root, 'deploy/stages')).filter((name) => name.endsWith('.sh'));
    expect(loaded.toSorted()).toEqual(files.map((name) => name.slice(0, -3)).toSorted());
    expect(main.indexOf('for _stage_file in')).toBeLessThan(main.indexOf('\nfetch_release'));
  });

  // Two files with one function name: the one loaded last would win without a word.
  it('defines each function once', () => {
    const names = [...deployCode().matchAll(/^([a-z_0-9]+)\(\) *\{/gm)].map((match) => match[1]);
    expect(names.length).toBeGreaterThan(80);
    expect(names.filter((name, i) => names.indexOf(name) !== i)).toEqual([]);
  });
});
