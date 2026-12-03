import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = join(__dirname, '../..');

describe('self-hosted PDF.js data', () => {
  it('matches the installed pdfjs-dist version', () => {
    const installed = (JSON.parse(readFileSync(join(root, 'node_modules/pdfjs-dist/package.json'), 'utf8')) as { version: string }).version;
    const vendored = readFileSync(join(root, 'public/vendor/pdfjs/VERSION'), 'utf8').trim();
    expect(vendored, 'refresh public/vendor/pdfjs (see its README.md)').toBe(installed);
  });
});
