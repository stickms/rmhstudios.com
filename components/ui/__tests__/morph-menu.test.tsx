import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { DURATION, EASE } from '@/lib/motion';
import { MORPH_MENU, MorphMenu, MorphMenuCard, morphMenuLayout, type MorphMenuGroup } from '../morph-menu';

const css = readFileSync(join(process.cwd(), 'components/ui/morph-menu.css'), 'utf8');
const bare = css.replace(/\/\*[\s\S]*?\*\//g, '');

const item = (id: string) => ({ id, name: `Name ${id}`, label: <span>{id}</span>, panel: <p>cards {id}</p> });
const groups: MorphMenuGroup[] = [
  { id: 'a', label: 'First', items: [item('one'), item('two'), item('three')] },
  { id: 'b', label: 'Second', items: [item('four'), item('five')] },
];

/** React writes `popoverTarget` camelCase; HTML attribute names are case-insensitive, so browsers read it the same. */
const lower = (h: string) => h.replace(/popoverTargetAction=/g, 'popovertargetaction=').replace(/popoverTarget=/g, 'popovertarget=');

const render = () =>
  lower(renderToStaticMarkup(
    <MorphMenu id="nav" label="Menu" closeLabel="Close" backLabel="Back" groups={groups} footer={<i>foot</i>} />,
  ));

describe('MorphMenu: markup', () => {
  const html = render();

  it('opens from a trigger that names the panel and carries no static aria-expanded', () => {
    const trigger = html.match(/<button[^>]*mm-trigger[^>]*>/)![0];
    expect(trigger).toMatch(/popovertarget="nav"/);
    expect(trigger).toMatch(/aria-controls="nav"/);
    expect(html).not.toContain('aria-expanded');
    expect(html).toMatch(/<div id="nav" popover="auto" role="dialog" aria-label="Menu" data-slot="morph-menu"/);
  });

  it('puts the close button first, with autofocus and a visible label', () => {
    const panel = html.slice(html.indexOf('id="nav"'));
    const first = panel.match(/<button[^>]*>/)![0];
    expect(first).toContain('popovertargetaction="hide"');
    expect(first).toMatch(/autofocus/i);
    expect(panel).toContain('<span class="mm-close__label">Close</span>');
  });

  it('follows every row with its own nested panel, opened by that row', () => {
    const pairs = [...html.matchAll(/<button type="button" popovertarget="([^"]+)" aria-controls="\1"[^>]*class="mm-row"[^>]*>.*?<\/button><div id="([^"]+)" popover="auto" role="group"/g)];
    expect(pairs.map((m) => m[1])).toEqual(['nav-one', 'nav-two', 'nav-three', 'nav-four', 'nav-five']);
    for (const m of pairs) expect(m[2]).toBe(m[1]);
  });

  it('starts each panel with an autofocus back button and gives it the row origin', () => {
    expect(html.match(/popovertargetaction="hide" autofocus="" class="lq-act mm-back"/g)).toHaveLength(5);
    expect(html).toMatch(/id="nav-one"[^>]*style="--mm-origin-y:/);
  });

  it('steps the first group 0..n-1 and every later row and heading n', () => {
    const { rows, headingSteps } = morphMenuLayout(groups);
    expect(rows.map((r) => r.step)).toEqual([0, 1, 2, 3, 3]);
    expect(headingSteps).toEqual([0, 3]);
    expect(html).toContain('--mm-step:3');
  });

  it('measures each row centre from the fixed geometry', () => {
    const g = MORPH_MENU;
    const { rows } = morphMenuLayout(groups);
    const top = g.border + g.padding + g.closeRow + g.heading;
    expect(rows[0]!.y).toBe(top + g.row / 2);
    expect(rows[2]!.y).toBe(top + g.row * 2.5);
    expect(rows[3]!.y).toBe(top + g.row * 3 + g.groupGap + g.heading + g.row / 2);
    expect(html).toContain(`--mm-y-0:${rows[0]!.y}px`);
  });

  it('renders cards with their stagger index', () => {
    const card = renderToStaticMarkup(
      <MorphMenuCard index={2} variant="picture" className="x">
        hi
      </MorphMenuCard>,
    );
    expect(card).toContain('data-slot="morph-menu-card"');
    expect(card).toContain('--mm-card-i:2');
    expect(card).toContain('class="mm-card x"');
  });
});

describe('morph-menu.css', () => {
  const kebab = (s: string) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

  it('repeats every DURATION.morph* token in milliseconds', () => {
    const keys = Object.keys(DURATION).filter((k) => k.startsWith('morph'));
    expect(keys.length).toBe(19);
    for (const key of keys) {
      const ms = Math.round(DURATION[key as keyof typeof DURATION] * 1000);
      expect(bare, key).toContain(`--mm-t-${kebab(key)}: ${ms}ms;`);
    }
  });

  it('repeats the two measured curves', () => {
    for (const [key, name] of [
      ['inOutPower4', '--mm-ease-in-out-power4'],
      ['outCubic', '--mm-ease-out-cubic'],
    ] as const) {
      const [a, b, c, d] = EASE[key];
      expect(bare).toContain(`${name}: cubic-bezier(${a}, ${b}, ${c}, ${d});`);
    }
  });

  it('uses transitions only: no keyframes, no transition: all, no hex colour', () => {
    expect(bare).not.toMatch(/@keyframes/);
    expect(bare).not.toMatch(/transition:\s*all\b/);
    expect(bare).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
  });

  it('has the Still rule', () => {
    expect(bare).toMatch(/html\[data-jelly-motion='still'\][^{]*\.mm[^{]*\{\s*transition: none/);
  });
});
