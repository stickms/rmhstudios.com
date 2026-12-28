import { describe, expect, it } from 'vitest';
import { cardLine, cardWords } from '../page-copy';

const words = (title: string, section: string | null = null, path = '/x') =>
  cardWords({ title, description: 'D.' }, path, section);

describe('the words of a page card', () => {
  it('sets the part of the site a title names as the small line, and leaves the site itself out', () => {
    expect(words('Fares | RMH Cars')).toMatchObject({ title: 'Fares', eyebrow: 'RMH Cars' });
    expect(words('Careers — RMH Capital')).toMatchObject({ title: 'Careers', eyebrow: 'RMH Capital' });
    expect(words('Incidents | RMH Strategies | RMH Studios')).toMatchObject({
      title: 'Incidents',
      eyebrow: 'RMH Strategies',
    });
    expect(words('Terms of Service | RMH Studios', 'Legal')).toMatchObject({
      title: 'Terms of Service',
      eyebrow: 'Legal',
    });
    expect(words('Login | RMH')).toMatchObject({ title: 'Login', eyebrow: '' });
  });

  it('keeps a dash that belongs to the title', () => {
    expect(words('The cellar — Rebar & Rutabaga', null, '/rebar-rutabaga/cellar').title).toBe('The cellar');
    expect(words('Winter — a retrospective | RMH Studios').title).toBe('Winter — a retrospective');
  });

  it('keeps whole sentences, then whole words', () => {
    expect(cardLine('Short enough.')).toBe('Short enough.');
    expect(cardLine('Raised at an $11.2 billion equity value. RMHan Stanley advised.', 60)).toBe(
      'Raised at an $11.2 billion equity value.',
    );
    const first = 'A first sentence that is long enough to stand on its own.';
    expect(cardLine(`${first} ${'And a second one that does not fit. '.repeat(4)}`, 80)).toBe(first);
    const long = cardLine('word '.repeat(60), 50);
    expect(long).toMatch(/^(word )+word…$/);
    expect(long.length).toBeLessThanOrEqual(50);
    expect(long.endsWith('…')).toBe(true);
    expect(cardLine('One of nine spherified courses at Rebar & Rutabaga, a tasting room.', 42)).toBe(
      'One of nine spherified courses at Rebar…',
    );
    expect(cardLine('Seven daily brain games, fresh at the start of every day.', 40)).toBe(
      'Seven daily brain games, fresh…',
    );
  });

  it('leaves out the opening that repeats the title and the brand', () => {
    expect(cardLine('Play Altair on RMH Studios. Survive the swarm.')).toBe('Survive the swarm.');
    expect(cardLine('Play Counter-Strike on RMH Studios.')).toBe('Play Counter-Strike on RMH Studios.');
  });
});
