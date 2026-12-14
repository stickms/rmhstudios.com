/**
 * Record checks: Crossref's update records read as notices. The Wakefield record is the real `updated-by` block
 * Crossref returned for 10.1016/S0140-6736(97)11096-0 (read 13 Dec 2026), Retraction Watch's two records on it.
 */
import { describe, expect, it } from 'vitest';
import {
  bannerGroup,
  flagWithoutNotice,
  groupOf,
  noticeKind,
  noticesFromRecord,
  notInCrossref,
  type Notice,
  type RawNoticeRecord,
} from '@/lib/rmh-research/scholar/notices';

const WAKEFIELD: RawNoticeRecord = {
  DOI: '10.1016/s0140-6736(97)11096-0',
  'updated-by': [
    {
      DOI: '10.1016/s0140-6736(04)15715-2',
      type: 'correction',
      label: 'Correction',
      source: 'retraction-watch',
      updated: { 'date-parts': [[2004, 3, 6]] },
    },
    {
      DOI: '10.1016/s0140-6736(10)60175-4',
      type: 'retraction',
      label: 'Retraction',
      source: 'retraction-watch',
      updated: { 'date-parts': [[2010, 2, 6]] },
    },
  ],
};

const READ = '2026-12-13T10:00:00.000Z';

const n = (kind: Notice['kind'], date: string | null, source: Notice['source'] = 'publisher'): Notice => ({ kind, label: kind, doi: null, date, source });

describe('noticesFromRecord', () => {
  it('reads the Wakefield record as a correction then a retraction, both recorded by Retraction Watch', () => {
    const out = noticesFromRecord(WAKEFIELD, '10.1016/S0140-6736(97)11096-0', READ);
    expect(out.doi).toBe('10.1016/s0140-6736(97)11096-0');
    expect(out.inCrossref).toBe(true);
    expect(out.notices.map((x) => [x.kind, x.date, x.source, x.doi])).toEqual([
      ['correction', '2004-03-06', 'retraction-watch', '10.1016/s0140-6736(04)15715-2'],
      ['retraction', '2010-02-06', 'retraction-watch', '10.1016/s0140-6736(10)60175-4'],
    ]);
    expect(out.noticeFor).toEqual([]);
    expect(bannerGroup(out.notices)).toBe('withdrawn');
  });

  it('reads `update-to` as what a notice record is a notice for', () => {
    const out = noticesFromRecord(
      {
        DOI: '10.1016/s0140-6736(10)60175-4',
        'update-to': [{ DOI: '10.1016/S0140-6736(97)11096-0', type: 'retraction', source: 'retraction-watch', updated: { 'date-parts': [[2010, 2, 6]] } }],
      },
      '10.1016/s0140-6736(10)60175-4',
      READ,
    );
    expect(out.notices).toEqual([]);
    expect(out.noticeFor).toEqual([
      { kind: 'retraction', label: 'retraction', doi: '10.1016/s0140-6736(97)11096-0', date: '2010-02-06', source: 'retraction-watch' },
    ]);
  });

  it('keeps an unknown type as `other` with its label, and a missing source as the publisher', () => {
    const out = noticesFromRecord({ 'updated-by': [{ DOI: '10.1/x', type: 'comment', label: 'Comment', updated: { 'date-parts': [[2020, 5]] } }] }, '10.1/y', READ);
    expect(out.notices[0]).toEqual({ kind: 'other', label: 'Comment', doi: '10.1/x', date: '2020-05', source: 'publisher' });
    expect(bannerGroup(out.notices)).toBeNull();
  });

  it('folds the same notice listed by the publisher and by Retraction Watch, keeping Retraction Watch', () => {
    const dup = { DOI: '10.1/R', type: 'retraction', updated: { 'date-parts': [[2019, 1, 2]] } };
    const out = noticesFromRecord({ 'updated-by': [{ ...dup, source: 'publisher' }, { ...dup, source: 'retraction-watch' }] }, '10.1/p', READ);
    expect(out.notices).toHaveLength(1);
    expect(out.notices[0]!.source).toBe('retraction-watch');
  });

  it('answers a DOI Crossref does not hold as such, never as a clean record', () => {
    expect(notInCrossref('10.5061/DRYAD.X', READ)).toEqual({ doi: '10.5061/dryad.x', inCrossref: false, notices: [], noticeFor: [], readAt: READ });
  });
});

describe('kinds and groups', () => {
  it('maps every Crossref update type the plan names', () => {
    expect(noticeKind('retraction')).toBe('retraction');
    expect(noticeKind('partial_retraction')).toBe('partial-retraction');
    expect(noticeKind('expression_of_concern')).toBe('expression-of-concern');
    expect(noticeKind('corrigendum')).toBe('correction');
    expect(noticeKind('clarification')).toBe('correction');
    expect(noticeKind('erratum')).toBe('erratum');
    expect(noticeKind('new_version')).toBe('new-version');
    expect(noticeKind('Expression of Concern')).toBe('expression-of-concern');
    expect(noticeKind(null)).toBe('other');
    expect(groupOf('removal')).toBe('withdrawn');
    expect(groupOf('addendum')).toBe('corrected');
    expect(groupOf('reinstatement')).toBe('other');
  });

  it('puts the most severe group on the banner: withdrawn, then concern, then corrected', () => {
    expect(bannerGroup([n('correction', '2001-01-01'), n('expression-of-concern', '2002-01-01')])).toBe('concern');
    expect(bannerGroup([n('expression-of-concern', '2002-01-01'), n('withdrawal', '2003-01-01')])).toBe('withdrawn');
    expect(bannerGroup([n('erratum', '2003-01-01')])).toBe('corrected');
    expect(bannerGroup([])).toBeNull();
  });

  it('a later reinstatement lifts the withdrawn banner, and an earlier one does not', () => {
    expect(bannerGroup([n('retraction', '2015-01-01'), n('reinstatement', '2016-06-01')])).toBeNull();
    expect(bannerGroup([n('reinstatement', '2014-01-01'), n('retraction', '2015-01-01')])).toBe('withdrawn');
  });

  it("says when OpenAlex's retracted flag has no retraction in Crossref behind it", () => {
    expect(flagWithoutNotice(true, [])).toBe(true);
    expect(flagWithoutNotice(true, [n('correction', '2001-01-01')])).toBe(true);
    expect(flagWithoutNotice(true, [n('retraction', '2001-01-01')])).toBe(false);
    expect(flagWithoutNotice(false, [])).toBe(false);
  });
});
