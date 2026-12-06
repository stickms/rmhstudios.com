/**
 * s17-11: the "Weekly" line on a party's row and page, and the dialog's repeat fields. No DOM: they render to markup.
 */
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_key: string, o: { defaultValue: string; [k: string]: unknown }) =>
      o.defaultValue.replace(/\{\{(\w+)\}\}/g, (_m, name: string) => String(o[name])),
    i18n: { language: 'en' },
  }),
}));
import { renderToStaticMarkup } from 'react-dom/server';
import type { PartyDTO } from '@/lib/rmhtube/parties.contract';
import { endOfDayMs } from '@/lib/rmhtube/weekly';
import RepeatFields from '../RepeatFields';
import WeeklyLabel from '../WeeklyLabel';
import { formatUntilDay } from '../party-format';

const party = (over: Partial<PartyDTO> = {}): PartyDTO => ({
  roomId: 'ABC123',
  name: 'Film club',
  description: null,
  scheduledFor: '2027-03-14T01:00:00.000Z',
  isPublic: true,
  maxMembers: 20,
  host: { id: 'h', name: 'Host', image: null },
  goingCount: 0,
  firstGoing: [],
  viewerGoing: false,
  viewerIsHost: false,
  closed: false,
  repeatWeekly: false,
  repeatUntil: null,
  repeatTz: null,
  ...over,
});

describe('WeeklyLabel', () => {
  it('renders nothing for a party that does not repeat', () => {
    expect(renderToStaticMarkup(<WeeklyLabel party={party()} locale="en" />)).toBe('');
  });

  it('says Weekly for a series with no end', () => {
    const html = renderToStaticMarkup(
      <WeeklyLabel party={party({ repeatWeekly: true, repeatTz: 'America/New_York' })} locale="en" />,
    );
    expect(html).toContain('Weekly');
    expect(html).not.toContain('until');
  });

  it('says Weekly · until with the end day in the host’s zone', () => {
    const until = new Date(endOfDayMs('2027-03-14', 'America/New_York')!).toISOString();
    const html = renderToStaticMarkup(
      <WeeklyLabel
        party={party({ repeatWeekly: true, repeatUntil: until, repeatTz: 'America/New_York' })}
        locale="en"
      />,
    );
    expect(html).toContain('Weekly · until Mar 14, 2027');
  });
});

describe('formatUntilDay: dates render the same on the server and in the browser', () => {
  it('reads the end day in the stored zone, whatever zone the machine is in', () => {
    const end = new Date(endOfDayMs('2027-03-14', 'America/New_York')!).toISOString();
    expect(formatUntilDay(end, 'America/New_York', 'en')).toBe('Mar 14, 2027');
    // Read in UTC the same instant is already the 15th: the stored zone is what makes it the 14th.
    expect(formatUntilDay(end, 'UTC', 'en')).toBe('Mar 15, 2027');
    expect(formatUntilDay(end, null, 'en')).toBe('Mar 15, 2027');
  });
});

describe('RepeatFields', () => {
  const noop = () => undefined;

  it('shows the switch alone while the party does not repeat', () => {
    const html = renderToStaticMarkup(
      <RepeatFields weekly={false} onWeeklyChange={noop} untilDay="" onUntilDayChange={noop} />,
    );
    expect(html).toContain('Repeat weekly');
    expect(html).toContain('for="party-repeat"');
    expect(html).not.toContain('party-until');
  });

  it('adds a labelled end day when it repeats', () => {
    const html = renderToStaticMarkup(
      <RepeatFields weekly onWeeklyChange={noop} untilDay="2027-03-14" onUntilDayChange={noop} />,
    );
    expect(html).toContain('for="party-until"');
    expect(html).toContain('id="party-until"');
    expect(html).toContain('type="date"');
    expect(html).toContain('value="2027-03-14"');
    expect(html).toContain('Until (optional)');
  });
});
