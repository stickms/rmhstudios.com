/**
 * Weekly watches, the pure part: the watch key and filter, when a member is due, what is new to a watch and what it
 * remembers, and the email. On real OpenAlex lists (fixtures/cosci: the newest works tagged `medieval-trade` and
 * `short-sleep-duration` over three weeks to 14 Dec 2026).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { toWorkSummary, type RawWork } from '../scholar/openalex.server';
import {
  bylineOf,
  dayLabel,
  freshPapers,
  isWatchNames,
  memberDue,
  nextSent,
  paperOf,
  renderWatchEmail,
  WATCH_GAP_MS,
  WATCH_SENT_KEEP,
  watchFilter,
  watchKey,
  type WatchName,
} from '../watch/watch';

const rows = (name: string) =>
  (JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8')).results as RawWork[]).map((r) => paperOf(toWorkSummary(r)));
const MEDTRADE = rows('oa-watch-medieval-trade.json');
const SLEEP = rows('oa-watch-short-sleep.json');
const MED: WatchName[] = [{ kind: 'keyword', id: 'medieval-trade', name: 'medieval commerce' }];
const URLS = { siteUrl: 'https://rmhstudios.com', unsubscribeUrl: 'https://rmhstudios.com/u?t=1', manageUrl: 'https://rmhstudios.com/rmh-research/topics' };

describe('watch key and filter', () => {
  it('names a set of picks the same whatever their order, once each', () => {
    const a = watchKey([{ kind: 'topic', id: 'T12345' }, { kind: 'keyword', id: 'medieval-trade' }]);
    expect(a).toBe('T12345,medieval-trade');
    expect(watchKey([{ kind: 'keyword', id: 'medieval-trade' }, { kind: 'topic', id: 'T12345' }, { kind: 'topic', id: 'T12345' }])).toBe(a);
  });

  it('asks for the last three weeks, no paratext, nothing dated ahead', () => {
    expect(watchFilter([{ kind: 'keyword', id: 'medieval-trade' }], '2026-12-14')).toBe(
      'keywords.id:medieval-trade,is_paratext:false,to_publication_date:2026-12-14,from_publication_date:2026-11-23',
    );
  });

  it('accepts only one to three well-formed names', () => {
    expect(isWatchNames(MED)).toBe(true);
    expect(isWatchNames([])).toBe(false);
    expect(isWatchNames([...MED, ...MED, ...MED, ...MED])).toBe(false);
    expect(isWatchNames([{ kind: 'author', id: 'A1', name: 'x' }])).toBe(false);
  });
});

describe('when a member is due', () => {
  const now = new Date('2026-12-14T15:17:00Z');
  it('is due before any watch was served, and once the latest serving is six and a half days old', () => {
    expect(memberDue([null, null], now)).toBe(true);
    expect(memberDue([new Date(now.getTime() - WATCH_GAP_MS)], now)).toBe(true);
    expect(memberDue([new Date(now.getTime() - WATCH_GAP_MS + 60_000)], now)).toBe(false);
  });

  it('waits for the next slot when a new watch joins a member served this week', () => {
    expect(memberDue([new Date('2026-12-11T15:17:00Z'), null], now)).toBe(false);
  });

  it('keeps a job that started a few minutes late on the same weekday', () => {
    expect(memberDue([new Date('2026-12-07T15:40:00Z')], now)).toBe(true);
  });
});

describe('what is new to a watch', () => {
  it('leaves out what the watch already sent, keeping the newest-first order', () => {
    const sent = MEDTRADE.slice(0, 3).map((p) => p.id);
    const fresh = freshPapers(MEDTRADE, sent);
    expect(fresh).toHaveLength(MEDTRADE.length - 3);
    expect(fresh[0]!.id).toBe(MEDTRADE[3]!.id);
    expect(freshPapers(MEDTRADE, MEDTRADE.map((p) => p.id))).toEqual([]);
  });

  it('remembers the new ones first, each once, and at most two hundred', () => {
    expect(nextSent(['W1', 'W2'], ['W3', 'W1'])).toEqual(['W3', 'W1', 'W2']);
    const long = Array.from({ length: WATCH_SENT_KEEP }, (_, i) => `W${i + 10}`);
    const next = nextSent(long, ['W1']);
    expect(next).toHaveLength(WATCH_SENT_KEEP);
    expect(next[0]).toBe('W1');
  });

  it('reads real rows as titles, short bylines, venues and dates', () => {
    expect(MEDTRADE[0]).toEqual({
      id: 'W7250388735',
      title: 'Cenovalıların Trabzon ve Çevresindeki Faaliyetleri (1261-1461)',
      byline: 'Bekir SARIYILDIZ',
      venue: 'Gazi Akademik Bakış',
      date: '2026-12-11',
    });
    const three = MEDTRADE.find((p) => p.id === 'W7250273926')!;
    expect(three.byline).toBe('Samuela Simion, Raissa De Gruttola et al.');
    expect(bylineOf({ authors: [], moreAuthors: false })).toBe('');
    expect(dayLabel('2026-12-09')).toBe('9 Dec 2026');
    expect(dayLabel(null)).toBeNull();
  });
});

describe('the email', () => {
  it('names one watch in the subject, links each paper and the whole list, and says how to stop', () => {
    const email = renderWatchEmail([{ names: MED, picks: 'medieval-trade', papers: MEDTRADE.slice(0, 5), more: MEDTRADE.length - 5 }], URLS);
    expect(email.subject).toBe('24 new papers on medieval commerce');
    expect(email.html).toContain('href="https://rmhstudios.com/rmh-research/paper/W7250388735"');
    expect(email.html).toContain('href="https://rmhstudios.com/rmh-research/topics?pick=medieval-trade&amp;order=newest"');
    expect(email.html).toContain('19 more, and the whole list');
    expect(email.html).toContain('href="https://rmhstudios.com/u?t=1"');
    expect(email.text).toContain('Turn these emails off: https://rmhstudios.com/u?t=1');
    expect(email.text).toContain('Bekir SARIYILDIZ · Gazi Akademik Bakış · 11 Dec 2026');
  });

  it('counts across watches when there are several, and says one paper plainly', () => {
    const two = renderWatchEmail(
      [
        { names: MED, picks: 'medieval-trade', papers: MEDTRADE.slice(0, 2), more: 0 },
        { names: [{ kind: 'keyword', id: 'short-sleep-duration', name: 'short sleep duration' }], picks: 'short-sleep-duration', papers: SLEEP.slice(0, 5), more: 20 },
      ],
      URLS,
    );
    expect(two.subject).toBe('27 new papers on 2 topics you watch');
    const one = renderWatchEmail([{ names: MED, picks: 'medieval-trade', papers: MEDTRADE.slice(0, 1), more: 0 }], URLS);
    expect(one.subject).toBe('A new paper on medieval commerce');
    expect(one.html).toContain('The whole list');
  });

  it('escapes what the indexes send', () => {
    const email = renderWatchEmail(
      [{ names: MED, picks: 'medieval-trade', papers: [{ id: 'W1', title: '<script>x</script> & "y"', byline: 'A <b>', venue: null, date: null }], more: 0 }],
      URLS,
    );
    expect(email.html).not.toContain('<script>');
    expect(email.html).toContain('&lt;script&gt;x&lt;/script&gt; &amp; &quot;y&quot;');
    expect(email.html).toContain('A &lt;b&gt;');
  });
});
