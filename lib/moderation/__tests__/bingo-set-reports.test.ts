import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { REMOVABLE_REPORT_ENTITY_TYPES, REPORT_ENTITY_TYPES } from '@/lib/moderation/report-schema';

/**
 * A member's bingo set goes through the existing report flow as `bingo-set`: reportable, removable (the takedown closes it
 * to everyone but its owner), shown to the admin by its words, and owned by the member who made it. The route and triage
 * pull in the database and the session, so they are read at source level, as the other report tests do.
 */
const root = join(__dirname, '..', '..', '..');
const read = (p: string) => readFileSync(join(root, p), 'utf8');

describe('bingo-set reports', () => {
  it('is reportable and removable', () => {
    expect(REPORT_ENTITY_TYPES).toContain('bingo-set');
    expect(REMOVABLE_REPORT_ENTITY_TYPES).toContain('bingo-set');
  });

  it('has a takedown branch that hides the set, and an admin snippet with its words', () => {
    const triage = read('lib/moderation/triage.server.ts');
    expect(triage.slice(triage.indexOf('async function takedownReportedContent'))).toContain("'bingo-set'");
    expect(triage).toContain('hideBingoSet(entityId)');
    expect(triage).toContain("groupKey('bingo-set', id)");
  });

  it('resolves the reported member as the set’s owner', () => {
    const route = read('lib/moderation/api/moderation.report.server.ts');
    expect(route).toContain("case 'bingo-set'");
    expect(route).toContain('bingoSetReportAuthor(entityId)');
  });

  it('is named in the reporter’s own list', () => {
    const panel = read('components/moderation/MyReportsPanel.tsx');
    expect(panel).toContain("'bingo-set': t('kind-bingo-set'");
    expect(panel).toContain("'bingo-set': t('gone-bingo-set'");
  });
});
