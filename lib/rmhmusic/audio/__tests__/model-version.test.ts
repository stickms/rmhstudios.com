import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = join(__dirname, '../../../..');

describe('self-hosted Basic Pitch model', () => {
  it('matches the installed @spotify/basic-pitch version and file', () => {
    const installed = (
      JSON.parse(readFileSync(join(root, 'node_modules/@spotify/basic-pitch/package.json'), 'utf8')) as {
        version: string;
      }
    ).version;
    expect(
      readFileSync(join(root, 'public/vendor/basic-pitch/VERSION'), 'utf8').trim(),
      'refresh public/vendor/basic-pitch (see its README.md)',
    ).toBe(installed);
    const shipped = readFileSync(join(root, 'node_modules/@spotify/basic-pitch/model/model.json'));
    expect(readFileSync(join(root, 'public/vendor/basic-pitch/model.json')).equals(shipped)).toBe(true);
  });
});
