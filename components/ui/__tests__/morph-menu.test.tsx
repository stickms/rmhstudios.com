import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { DURATION, EASE } from '@/lib/motion';
import { MorphMenuCard, MorphPanel, MorphPanelTrigger, morphAnchorStyle } from '../morph-menu';

const css = readFileSync(join(process.cwd(), 'components/ui/morph-menu.css'), 'utf8');
const bare = css.replace(/\/\*[\s\S]*?\*\//g, '');

/** React writes `popoverTarget` camelCase; HTML attribute names are case-insensitive, so browsers read it the same. */
const lower = (h: string) => h.replace(/popoverTargetAction=/g, 'popovertargetaction=').replace(/popoverTarget=/g, 'popovertarget=');

const trigger = lower(
  renderToStaticMarkup(
    <MorphPanelTrigger panelId="p1" anchor="--mp-one" className="x">
      Open one
    </MorphPanelTrigger>,
  ),
);
const panel = lower(
  renderToStaticMarkup(
    <MorphPanel id="p1" label="One" closeLabel="Close" anchor="--mp-one" tint="capital">
      <p>cards</p>
    </MorphPanel>,
  ),
);

describe('MorphPanelTrigger and MorphPanel: markup', () => {
  it('is a real button that names the panel it opens and carries no handler or static aria-expanded', () => {
    expect(trigger).toMatch(/^<button type="button" popovertarget="p1" aria-controls="p1" data-slot="morph-panel-trigger" class="mp-trigger x">Open one<\/button>$/);
    expect(trigger).not.toMatch(/\son[a-z]+=/);
    expect(trigger).not.toContain('aria-expanded');
  });

  it('is a named popover dialog anchored to its folder', () => {
    expect(panel).toMatch(/<div id="p1" popover="auto" role="dialog" aria-label="One" data-slot="morph-panel" class="mp surface-overlay"/);
    expect(panel).toContain('position-anchor:--mp-one');
    expect(panel).not.toMatch(/\son[a-z]+=/);
  });

  it('puts the close button first, with autofocus, hide and a visible word', () => {
    const first = panel.match(/<button[^>]*>/)![0];
    expect(first).toContain('popovertarget="p1"');
    expect(first).toContain('popovertargetaction="hide"');
    expect(first).toMatch(/autofocus/i);
    expect(panel).toContain('<span class="mp-close__label">Close</span>');
    expect(panel.indexOf('<button')).toBeLessThan(panel.indexOf('<p>cards</p>'));
  });

  it('carries the folder colour on a tint layer, and none without a tint', () => {
    expect(panel).toContain('class="mp__tint" data-chip="capital"');
    const plain = renderToStaticMarkup(
      <MorphPanel id="p2" label="Two" closeLabel="Close" anchor="--mp-two">
        x
      </MorphPanel>,
    );
    expect(plain).toContain('class="mp__tint"');
    expect(plain).not.toContain('data-chip');
  });

  it('names the anchor on the host', () => {
    expect(morphAnchorStyle('--mp-one')).toEqual({ anchorName: '--mp-one' });
  });

  it('renders cards with their stagger index', () => {
    const card = renderToStaticMarkup(
      <MorphMenuCard index={2} variant="picture" className="x">
        hi
      </MorphMenuCard>,
    );
    expect(card).toContain('data-slot="morph-menu-card"');
    expect(card).toContain('--mp-card-i:2');
    expect(card).toContain('class="mp-card x"');
  });
});

describe('morph-menu.css', () => {
  const kebab = (s: string) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

  it('repeats every DURATION.morph* token in milliseconds', () => {
    const keys = Object.keys(DURATION).filter((k) => k.startsWith('morph'));
    expect(keys.length).toBe(10);
    for (const key of keys) {
      const ms = Math.round(DURATION[key as keyof typeof DURATION] * 1000);
      expect(bare, key).toContain(`--mp-t-${kebab(key)}: ${ms}ms;`);
    }
  });

  it('repeats the two measured curves', () => {
    for (const [key, name] of [
      ['inOutPower4', '--mp-ease-in-out-power4'],
      ['outCubic', '--mp-ease-out-cubic'],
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

  it('stretches the trigger over its host and positions the panel on the host', () => {
    expect(bare).toMatch(/\.mp-trigger::after\s*\{[^}]*position: absolute;[^}]*inset: 0;/);
    expect(bare).toContain('inline-size: min(anchor-size(width), calc(100vw - 32px));');
    expect(bare).toContain('inset-inline-start: anchor(start);');
  });

  it('starts the box on the folder and ends it filling the window between its margins', () => {
    // Closed and in @starting-style: the folder's own edges, held inside the margin (16px; 8px on a phone).
    for (const m of [16, 8]) {
      expect(bare).toContain(`inset-block-start: max(${m}px, anchor(top));`);
      expect(bare).toContain(`inset-block-end: max(${m}px, anchor(bottom));`);
      // Open: both block insets are the margin, so the panel fills the window's height wherever the folder sat.
      expect(bare).toMatch(new RegExp(`\\.mp:popover-open\\s*\\{\\s*inset(-block)?: ${m}px;`));
      expect(bare).toMatch(new RegExp(`@starting-style\\s*\\{\\s*\\.mp:popover-open\\s*\\{\\s*inset-block-start: max\\(${m}px, anchor\\(top\\)\\);`));
    }
    // The phone keeps its 8px inline insets open, starting on the folder's inline edges.
    expect(bare).toContain('inset-inline: max(8px, anchor(start)) max(8px, anchor(end));');
    // The insets ride the morph curve behind the corner radius, and the pinned fallbacks are gone.
    expect(bare).toMatch(/inset var\(--mp-t-morph\) var\(--mp-ease-in-out-power4\) var\(--mp-t-morph-lag\),/);
    expect(bare).not.toContain('position-try');
  });

  it('has the Still rule', () => {
    expect(bare).toMatch(/html\[data-jelly-motion='still'\][^{]*\.mp[^{]*\{\s*transition: none/);
  });
});
