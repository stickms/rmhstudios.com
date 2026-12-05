import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o: { defaultValue: string; [k: string]: unknown }) =>
      o.defaultValue.replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o[k] ?? '')),
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, ...rest }: { to: string; params?: { slug: string }; children: ReactNode }) => (
    <a href={params ? to.replace('$slug', params.slug) : to} {...rest}>
      {children}
    </a>
  ),
  useNavigate: () => () => undefined,
  useSearch: () => ({}),
}));
vi.mock('@/components/session/session-context', () => ({ useSession: () => ({ data: null, isPending: false }) }));
vi.mock('@/components/ui/select', () => ({
  Select: ({ value, children, ...rest }: { value: string; children: ReactNode; 'aria-label'?: string }) => (
    <select aria-label={rest['aria-label']} defaultValue={value}>
      {children}
    </select>
  ),
}));

import ActivityRail from './ActivityRail';
import RailFeed from './RailFeed';
import { railFiltersOn, toggleKeepOne } from './RailFilters';
import { LIVE_EVENT_TYPES } from '../ProgramMultiSelect';
import { liveQuery } from '../../medschools.queries';
import type { LiveEventDto } from '../../medschools.contract';

const ev = (id: string): LiveEventDto => ({
  id,
  eventType: 'ACCEPTANCE',
  program: 'PHD',
  school: { slug: 'duke', shortName: 'Duke', name: 'Duke University', degree: 'MD', city: 'Durham', state: 'NC' },
  occurredAt: '2026-11-20T15:04:00.000Z',
  source: 'ADMIT',
  wave: false,
});

/** The rail's list (its own chunk, mounted only from 1280px), with a page in the cache. */
function render(events: LiveEventDto[] | null): string {
  const qc = new QueryClient();
  if (events) qc.setQueryData(liveQuery({ limit: 15 }).queryKey, { events, nextCursor: 'x', asOf: 'now' });
  return renderToString(
    <QueryClientProvider client={qc}>
      <RailFeed filters={{ limit: 15 }} />
    </QueryClientProvider>,
  );
}
/** The rail's frame as the server draws it at every width. */
function frame(): string {
  const qc = new QueryClient();
  return renderToString(
    <QueryClientProvider client={qc}>
      <ActivityRail />
    </QueryClientProvider>,
  );
}

describe('ActivityRail', () => {
  it('server-renders the frame and a static skeleton list at every width, and fetches nothing there', () => {
    const html = frame();
    expect(html).toContain('Live activity');
    // The open-live link is an icon (owner 2026-11-24), named and titled.
    expect(html).toMatch(
      /<a href="\/med\/live" class="medapp-round" aria-label="Open live activity" title="Open live activity">/,
    );
    expect(html).not.toContain('Open live page');
    expect(html).toContain('aria-label="Search activity"');
    expect(html).toContain('data-rail-skeleton=""');
    expect(html.match(/medapp-skeleton--crest/g)).toHaveLength(8);
    expect(html).not.toMatch(/@keyframes|animation/);
  });

  it('shows the newest events as crest, name, status and time only: no place and no source line', () => {
    const html = render([ev('a1'), ev('a2')]);
    expect(html).toContain('href="/med/duke"');
    expect(html).toContain('Acceptance');
    // The rail drops the meta line (owner 2026-11-24); the live page keeps it.
    expect(html).not.toContain('Durham, NC');
    expect(html).not.toContain('Admit.org');
    expect(html).toContain('class="medapp-crestbadge"');
    expect(html).toMatch(/medapp-status-icon--xs medapp-status--accept medapp-crestbadge__badge" aria-hidden="true"/);
    expect(html).toMatch(/<time dateTime="[^"]+" tabindex="0"/);
    expect(html.match(/<li/g)).toHaveLength(2);
  });

  it('has a search and, beside it, one Filter button whose panel holds the event types and the programs', () => {
    const html = frame();
    expect(html).toContain('type="search"');
    expect(html).toContain('aria-label="Search activity"');
    expect(html).toContain('placeholder="School, city or state"');
    // Search first, then the button, on one row (owner 2026-12-04).
    const row = html.slice(html.indexOf('class="medapp-rail-search"'));
    expect(row.indexOf('type="search"')).toBeLessThan(row.indexOf('aria-label="Filters"'));
    // Nothing narrows the feed: the plain button, no count, and the panel in the HTML while closed.
    expect(html).toMatch(
      /<button type="button" class="medapp-round" aria-label="Filters" title="Filters" aria-expanded="false" aria-controls="[^"]+" aria-haspopup="dialog">/,
    );
    expect(html).not.toContain('medapp-railfilter__on');
    expect(html).toMatch(/role="dialog" aria-label="Filters" class="medapp-railfilter__panel" hidden=""/);
    // Every event type is a checked box with its status disc; every program too. No old multi-select triggers.
    const panel = html.slice(html.indexOf('medapp-railfilter__panel'));
    expect(panel.match(/<input type="checkbox" class="medapp-check"[^>]*checked=""/g)).toHaveLength(7 + 4);
    expect(panel.match(/medapp-status-icon medapp-status-icon--sm/g)).toHaveLength(7);
    expect(html).toContain('>Events</legend>');
    expect(html).toContain('>Programs</legend>');
    expect(html).not.toContain('medapp-multi__trigger');
    // Signed out there is no "My schools" and no reset (nothing is on).
    expect(html).not.toContain('My schools');
    expect(html).not.toContain('Show everything');
  });

  it('draws the sentinel only while more pages exist', () => {
    expect(render([ev('a1')])).toContain('h-px');
  });

  it('says so when nothing has loaded or matches', () => {
    // Before the first page: the same skeleton the server drew, never a "Loading" line.
    expect(render(null)).toContain('data-rail-skeleton=""');
    expect(render([])).toContain('Nothing matches yet.');
  });
});

describe('RailFilters rules', () => {
  it('counts each filter that narrows the feed', () => {
    const all = [...LIVE_EVENT_TYPES];
    expect(railFiltersOn(all, ['md', 'md-phd', 'do', 'do-phd'], null)).toBe(0);
    expect(railFiltersOn(['ACCEPTANCE'], ['md', 'md-phd', 'do', 'do-phd'], null)).toBe(1);
    expect(railFiltersOn(['ACCEPTANCE'], ['md'], { kind: 'cycle' })).toBe(3);
  });
  it('keeps at least one box on and the group order', () => {
    const keys = ['a', 'b', 'c'] as const;
    expect(toggleKeepOne(keys, ['c'], 'a')).toEqual(['a', 'c']);
    expect(toggleKeepOne(keys, ['a', 'c'], 'a')).toEqual(['c']);
    expect(toggleKeepOne(keys, ['c'], 'c')).toEqual(['c']);
  });
});
