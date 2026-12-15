/**
 * The briefing is model-written text drawn as blocks on the stack page: section heads, lists and paragraphs, and never
 * as HTML. A parse mistake here prints a list marker or a heading's hashes to every reader.
 */
import { describe, expect, it } from 'vitest';
import { briefingBlocks, cleanBriefing, directiveNumber } from '../briefing-format';

describe('briefingBlocks', () => {
  it('reads heads, runs of list lines and paragraphs, in order', () => {
    const body = '## The bottom line\n- Four wins.\n- One loss.\n\n## To the warriors\nNo apologies.\n\nStay lethal.';
    expect(briefingBlocks(body)).toEqual([
      { kind: 'head', text: 'The bottom line' },
      { kind: 'list', items: ['Four wins.', 'One loss.'] },
      { kind: 'head', text: 'To the warriors' },
      { kind: 'para', text: 'No apologies.' },
      { kind: 'para', text: 'Stay lethal.' },
    ]);
  });

  it('reads a briefing from before the sectioned format as paragraphs', () => {
    expect(briefingBlocks('Warriors, listen up.\n\nBriefing concluded.')).toEqual([
      { kind: 'para', text: 'Warriors, listen up.' },
      { kind: 'para', text: 'Briefing concluded.' },
    ]);
  });

  it('leaves markup in a line as text', () => {
    expect(briefingBlocks('<b>hi</b>')).toEqual([{ kind: 'para', text: '<b>hi</b>' }]);
  });
});

describe('cleanBriefing', () => {
  it('keeps heads and list lines, and flattens what the format does not have', () => {
    expect(cleanBriefing('# Title\r\n**Bold** line\n* one\n1. two\n\n\n\nEnd')).toBe(
      '## Title\nBold line\n- one\n- two\n\nEnd',
    );
  });
});

describe('directiveNumber', () => {
  it('numbers a day as the blog numbers a release', () => {
    expect(directiveNumber('2026-12-14')).toBe('RMH-DLK-1214');
  });
});
