/**
 * Spine Run's markup (Sprint 16, 22, FR-6): the start bar, the hud, the touch controls and the finish card render as real,
 * labelled buttons, with the strings they are given and the English fallbacks they carry. Rendered with react-dom/server:
 * no jsdom.
 */
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { FinishCard } from '../game/FinishCard';
import { Hud } from '../game/Hud';
import { StartBar } from '../game/StartBar';
import { TouchControls } from '../game/TouchControls';
import { gameLabels } from '../labels-game';

const noop = (): void => {};

describe('StartBar', () => {
  const html = renderToStaticMarkup(
    <StartBar labels={{}} finish="4,310 px to the finish" speed="Speed 700 px/s" onStart={noop} />,
  );
  it('has one Start button, the keys, the speed and the distance', () => {
    expect(html.match(/<button/g)).toHaveLength(1);
    expect(html).toContain('data-fly-game="start"');
    expect(html).toContain('>Start<');
    expect(html).toContain('Speed 700 px/s');
    expect(html).toContain('4,310 px to the finish');
    for (const key of ['Space', 'Hop', 'Steer', 'Faster', 'Brake']) expect(html).toContain(key);
    expect(html).toContain('aria-label="Spine Run"');
  });
  it('is the ink primary of the view', () => {
    expect(html).toContain('bg-site-accent');
  });
  it('takes its words from the labels', () => {
    const out = renderToStaticMarkup(
      <StartBar labels={{ 'game-start': 'Los', 'game-title': 'Wirbelsaeule' }} finish="" speed="" onStart={noop} />,
    );
    expect(out).toContain('>Los<');
    expect(out).toContain('aria-label="Wirbelsaeule"');
  });
});

describe('Hud', () => {
  it('has a timer and labelled mute and close buttons', () => {
    const html = renderToStaticMarkup(
      <Hud labels={{}} muted={false} time={() => '0:00.0'} onMute={noop} onClose={noop} />,
    );
    expect(html).toContain('role="timer"');
    expect(html).toContain('aria-label="Mute"');
    expect(html).toContain('aria-label="Close"');
    expect(html).toContain('aria-pressed="false"');
    expect(html.match(/<button/g)).toHaveLength(2);
  });
  it('names the mute button for what a press does', () => {
    const html = renderToStaticMarkup(<Hud labels={{}} muted time={() => ''} onMute={noop} onClose={noop} />);
    expect(html).toContain('aria-label="Unmute"');
    expect(html).toContain('aria-pressed="true"');
  });
});

describe('TouchControls', () => {
  it('has the four controls, each labelled', () => {
    const html = renderToStaticMarkup(<TouchControls labels={{}} onTouch={noop} />);
    expect(html.match(/<button/g)).toHaveLength(4);
    for (const name of ['Steer left', 'Steer right', 'Hop', 'Brake']) expect(html).toContain(`aria-label="${name}"`);
  });
});

describe('FinishCard', () => {
  it('shows the grade, the time, the breakdown and the best, with Again and Close', () => {
    const html = renderToStaticMarkup(
      <FinishCard
        labels={{}}
        result={{
          fell: false,
          time: '1:02.3',
          grade: 'A−',
          breakdown: '3 nodes + 40 words + 1 for jumps',
          best: 'Best 0:58.0',
          newBest: false,
        }}
        onAgain={noop}
        onClose={noop}
      />,
    );
    expect(html).toContain('A−');
    expect(html).toContain('1:02.3');
    expect(html).toContain('3 nodes + 40 words + 1 for jumps');
    expect(html).toContain('Best 0:58.0');
    expect(html).toContain('>Again<');
    expect(html).toContain('>Close<');
    expect(html).toContain('surface-overlay');
  });
  it('says "New best" for a new best, and "Fell in a hole" for a fall, which has no grade', () => {
    const best = renderToStaticMarkup(
      <FinishCard
        labels={{}}
        result={{ fell: false, time: '0:59.0', grade: 'B', breakdown: 'x', best: 'Best 0:59.0', newBest: true }}
        onAgain={noop}
        onClose={noop}
      />,
    );
    expect(best).toContain('New best');
    const fell = renderToStaticMarkup(
      <FinishCard
        labels={{}}
        result={{ fell: true, time: '0:10.0', grade: '', breakdown: '', best: '', newBest: false }}
        onAgain={noop}
        onClose={noop}
      />,
    );
    expect(fell).toContain('Fell in a hole');
    expect(fell).not.toContain('fly-game-grade');
  });
});

describe('the labels', () => {
  const t = ((key: string, o?: { defaultValue?: string }) => o?.defaultValue ?? key) as unknown as Parameters<
    typeof gameLabels
  >[0];
  const labels = gameLabels(t);
  it('are all in the game namespace under the game- prefix, with a default for each', () => {
    const keys = Object.keys(labels);
    expect(keys.length).toBeGreaterThan(20);
    for (const key of keys) {
      expect(key.startsWith('game-')).toBe(true);
      expect(labels[key]).not.toBe(key);
    }
  });
  it('carry the templates the game fills', () => {
    expect(labels['game-breakdown']).toBe('{{nodes}} nodes + {{words}} words + {{jumps}} for jumps');
    expect(labels['game-finished']).toContain('{{time}}');
    expect(labels['game-finished']).toContain('{{grade}}');
    expect(labels['game-finish']).toContain('{{px}}');
  });
});
