import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { PASSAGES_EXAMPLE } from '../examples';
import { findPassages, type PageItem } from '../passages';

/** The signed-out example is a real result: the engine, run again on the paper's text, still gives every sentence. */
describe('PASSAGES_EXAMPLE', () => {
  const pages: PageItem[][] = JSON.parse(readFileSync(join(__dirname, 'fixtures', 'passages', 'medicine.json'), 'utf8'));
  const report = findPassages(pages, 'passages');

  it('shows key passages the engine finds, on the pages and in the sections it gives', () => {
    for (const ex of PASSAGES_EXAMPLE.key) {
      expect(report.key).toContainEqual(expect.objectContaining({ text: ex.text, page: ex.page, section: ex.section }));
    }
  });

  it('shows limitations the engine finds, with their cue', () => {
    for (const ex of PASSAGES_EXAMPLE.limitations) {
      expect(report.limitations).toContainEqual(expect.objectContaining({ text: ex.text, page: ex.page, section: ex.section, cue: ex.cue }));
    }
  });
});
