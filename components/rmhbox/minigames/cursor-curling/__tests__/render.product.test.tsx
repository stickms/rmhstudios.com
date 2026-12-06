/**
 * Cursor Curling server-rendered pieces (the repo's component tests render to a string): the rink's rings and stones,
 * the sweep zone and the aim preview that only appear when given, the game's first screen, the history detail, and
 * the one frame loop the client has (it exists only while a stone moves, and is cancelled when that ends).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';
import type { HistoryDetailProps } from '@/lib/rmhbox/history-display-registry';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o?: Record<string, unknown>) =>
      String(o?.defaultValue ?? k).replace(/\{\{(\w+)\}\}/g, (_, v) => String(o?.[v] ?? '')),
  }),
}));

const { default: Rink } = await import('../Rink');
const { default: CursorCurlingGame } = await import('../CursorCurlingGame');
const { default: CursorCurlingHistoryDetail } = await import('../CursorCurlingHistoryDetail');

const seatOf = (id: string) => (id === 'u1' ? 0 : 1);
const initialOf = (id: string) => (id === 'u1' ? 'A' : 'B');

describe('Rink', () => {
  const html = renderToString(
    <Rink
      stones={[
        { userId: 'u1', x: 200, y: 110, inPlay: true },
        { userId: 'u2', x: 230, y: 90, inPlay: true },
        { userId: 'u2', x: 200, y: -4, inPlay: false },
      ]}
      seatOf={seatOf}
      initialOf={initialOf}
      label="The rink"
    />,
  );

  it('is an SVG with a spoken label, the four rings and the launch line, and no canvas', () => {
    expect(html).toContain('<svg');
    expect(html).toContain('aria-label="The rink"');
    expect(html).toContain('viewBox="0 0 400 600"');
    expect(html.match(/<circle/g)!.length).toBeGreaterThanOrEqual(4 + 1);
    expect(html).not.toContain('<canvas');
    for (const r of ['100', '70', '40', '15']) expect(html).toContain(`r="${r}"`);
  });

  it("draws the stones in play with the player's initial, and none that left the rink", () => {
    expect(html.match(/data-testid="cc-stone"/g)).toHaveLength(2);
    expect(html).toContain('>A</text>');
    expect(html).toContain('>B</text>');
    // Different seats, different colours
    expect(html).toContain('var(--app-accent)');
    expect(html).toContain('var(--app-success)');
  });

  it('shows the aim preview, the drag line and the sweep zone only when given them', () => {
    expect(html).not.toContain('cc-preview');
    expect(html).not.toContain('cc-pull');
    expect(html).not.toContain('cc-sweep-zone');
    const withAll = renderToString(
      <Rink
        stones={[]}
        seatOf={seatOf}
        initialOf={initialOf}
        label="x"
        preview={[
          [200, 550],
          [200, 500],
        ]}
        pull={{ from: [200, 300], to: [210, 380] }}
        sweepZone={{ x: 200, y: 300, heading: -Math.PI / 2 }}
      />,
    );
    expect(withAll).toContain('cc-preview');
    expect(withAll).toContain('cc-pull');
    expect(withAll).toContain('cc-sweep-zone');
  });

  it('crops to the house for the history and marks the closest stone with a heavier outline', () => {
    const house = renderToString(
      <Rink
        crop="house"
        stones={[{ userId: 'u1', x: 200, y: 100, inPlay: true }]}
        seatOf={seatOf}
        initialOf={initialOf}
        label="x"
        closestUserIds={['u1']}
      />,
    );
    expect(house).toContain('viewBox="86 -14 228 228"');
    expect(house).toContain('stroke-width="3"');
    expect(house).not.toContain('stroke-dasharray="6 6"');
  });
});

describe('CursorCurlingGame', () => {
  it('starts on a waiting line, with no rink and nothing moving', () => {
    const html = renderToString(<CursorCurlingGame playerId="u1" playerName="Ann" />);
    expect(html).toContain('Waiting for the first end');
    expect(html).not.toContain('<svg');
  });
});

describe("the client's one frame loop", () => {
  const dir = join(process.cwd(), 'components/rmhbox/minigames/cursor-curling');
  const strip = (src: string) => src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');

  it('lives in useStoneMotion alone, starts only while a stone moves and is cancelled when that ends', () => {
    const hook = strip(readFileSync(join(dir, 'useStoneMotion.ts'), 'utf8'));
    // Nothing is requested unless a stone is moving ...
    expect(hook).toMatch(/if \(!moving\) return undefined;/);
    // ... one frame is asked for at a time, from the effect or from its own callback ...
    expect(hook.match(/requestAnimationFrame\(/g)).toHaveLength(2);
    // ... and the pending one is cancelled by the effect's cleanup (moving ending, or unmount)
    expect(hook).toMatch(/return \(\) => cancelAnimationFrame\(frameId\);/);

    for (const file of ['CursorCurlingGame.tsx', 'Rink.tsx', 'CursorCurlingHistoryDetail.tsx']) {
      expect(strip(readFileSync(join(dir, file), 'utf8'))).not.toContain('requestAnimationFrame');
    }
  });

  it('binds its keys to the rink and nothing global', () => {
    const game = strip(readFileSync(join(dir, 'CursorCurlingGame.tsx'), 'utf8'));
    expect(game).toContain('onKeyDown={handleKeyDown}');
    expect(game).not.toMatch(/addEventListener\(\s*['"]key/);
    expect(game).not.toMatch(/document\.|window\./);
  });
});

describe('CursorCurlingHistoryDetail', () => {
  const props: HistoryDetailProps = {
    currentUserId: 'u1',
    players: [
      { userId: 'u1', userName: 'Ann', rank: 1, score: 160 },
      { userId: 'u2', userName: 'Ben', rank: 2, score: 40 },
    ],
    gameLog: {
      minigameId: 'cursor-curling',
      version: 1,
      lobbyId: 'L1',
      startedAt: 0,
      endedAt: 1,
      players: [
        { userId: 'u1', userName: 'Ann' },
        { userId: 'u2', userName: 'Ben' },
      ],
      initialState: { seats: ['u1', 'u2'], totalEnds: 1 },
      finalResults: [],
      actions: [
        { seq: 1, type: 'end_start', payload: { end: 1, throwOrder: ['u1', 'u2'] }, timestamp: 0 },
        {
          seq: 2,
          type: 'end_result',
          payload: {
            end: 1,
            scores: { u1: 160, u2: 40 },
            closestUserId: 'u1',
            stonePositions: [],
            stones: [
              { userId: 'u1', x: 204, y: 104, inPlay: true, zone: 'button', distance: 5.7, points: 150, closest: true },
              { userId: 'u2', x: 240, y: 140, inPlay: true, zone: 'outer', distance: 56.6, points: 30, closest: false },
            ],
            totals: { u1: 160, u2: 40 },
          },
          timestamp: 1,
        },
      ],
    } as unknown as HistoryDetailProps['gameLog'],
  };

  it("shows each end's house, every stone's ring, distance and points, the closest one marked, and the final scores", () => {
    const html = renderToString(<CursorCurlingHistoryDetail {...props} />);
    expect(html).toContain('End 1');
    expect(html).toContain('Button, 5.7 px from the button');
    expect(html).toContain('Outer ring, 56.6 px from the button');
    expect(html).toContain('Closest');
    expect(html).toContain('+150');
    expect(html).toContain('+30');
    expect(html).toContain('Final scores');
    expect(html.match(/data-testid="cc-stone"/g)).toHaveLength(2);
    // Names truncate inside their row at phone width
    expect(html).toContain('min-w-0 flex-1 truncate');
  });

  it('says a stone out of play is out of play, and renders with no ends at all', () => {
    const log = structuredClone(props.gameLog);
    const stones = (log.actions[1]!.payload as { stones: Array<Record<string, unknown>> }).stones;
    stones[1]!.inPlay = false;
    stones[1]!.zone = 'out';
    stones[1]!.points = 0;
    const html = renderToString(<CursorCurlingHistoryDetail {...props} gameLog={log} />);
    expect(html).toContain('Out of play');
    const empty = renderToString(<CursorCurlingHistoryDetail {...props} gameLog={{ ...props.gameLog, actions: [] }} />);
    expect(empty).toContain('Final scores');
    expect(empty).not.toContain('End 1');
  });
});
