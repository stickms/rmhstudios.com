import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_key: string, o: { defaultValue: string; [k: string]: unknown }) => {
      const tpl =
        o.count === 1 && typeof o.defaultValue_one === 'string' ? (o.defaultValue_one as string) : o.defaultValue;
      return tpl.replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o[k] ?? ''));
    },
    i18n: { language: 'en-US' },
  }),
}));

import type { MedSchoolFlowsRes } from '../medschools.contract';
import { FlowsView } from './FlowsSection';

const data: MedSchoolFlowsRes = {
  cycleYear: 2027,
  base: 25,
  edges: [
    { slug: 'yale', name: 'Yale School of Medicine', people: 15, pct: 62, medianGapDays: 9 },
    { slug: 'duke', name: 'Duke', people: 5, pct: 21, medianGapDays: -3 },
  ],
  weeks: [{ weekStart: '2027-10-04', people: 12 }],
  outcomes: [
    { eventType: 'ACCEPTANCE', people: 10, pct: 40 },
    { eventType: 'REJECTION', people: 5, pct: 20 },
  ],
};

describe('FlowsView', () => {
  const html = renderToString(<FlowsView data={data} />);

  it('says who reported, never "applicants", and the cycle and member count', () => {
    expect(html).toContain('Reported by Admit.org members, not all applicants.');
    expect(html).toContain('25 members reported an interview here in the 2027 cycle');
    expect(html).not.toMatch(/>[^<]*\bapplicants who\b/);
  });

  it('draws the Sankey and the ranked rows, in a scrollable labelled card, with share, members and gap in words', () => {
    expect(html).toContain('role="img"');
    expect(html).toContain('role="region"');
    expect(html).toContain('Yale School of Medicine');
    expect(html).toContain('62%');
    expect(html).toContain('15 members');
    expect(html).toContain('9 days later');
    expect(html).toContain('3 days earlier');
    expect(html).not.toContain('<table');
  });

  it('the public cohort keeps the school heading; the nearest-members cohort is "People like you" with its basis', () => {
    expect(html).toContain('Where else these members interviewed');
    expect(html).not.toContain('People like you');
    const you = renderToString(<FlowsView data={{ ...data, mode: 'you', basis: ['schools', 'program', 'timing'] }} />);
    expect(you).toContain('People like you');
    expect(you).toContain('Closest 25 members who interviewed here, ranked on your');
    expect(you).toContain('schools');
    expect(you).toContain('interview timing');
    expect(you).not.toContain('Where else these members interviewed');
  });

  it('shows the weekly timing rows', () => {
    expect(html).toContain('Week of Oct 4');
  });

  it('lists the outcomes at this school with members and share', () => {
    expect(html).toContain('Where these members stand');
    expect(html).toContain('Accepted');
    expect(html).toContain('Rejected');
    expect(html).not.toContain('Waitlisted');
    expect(html).toContain('10 members (40%)');
  });

  it('draws no outcomes block when none clears the floor', () => {
    const none = renderToString(<FlowsView data={{ ...data, outcomes: [] }} />);
    expect(none).not.toContain('Where these members stand');
  });

  it('says there are not enough reports yet when the school is under the floor', () => {
    const empty = renderToString(
      <FlowsView data={{ cycleYear: 2027, base: null, edges: [], weeks: [], outcomes: [] }} />,
    );
    expect(empty).toContain('Not enough reports yet');
    expect(empty).not.toContain('<svg');
  });
});
