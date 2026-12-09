import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import type { ReactNode } from 'react';
import { Tabs } from '../tabs';
import { AppTierContext } from '../app-tier-context';

const tabs = [
  {
    id: 'a',
    label: 'Alpha',
  },
  {
    id: 'b',
    label: 'Beta',
  },
];

describe('Tabs (Steel K5)', () => {
  it('is words on a rule on the site: one appearance, no thumb, no track, no press body', () => {
    const html = renderToStaticMarkup(<Tabs tabs={tabs} value="a" aria-label="t" />);
    expect(html).toContain('data-tab-appearance="rule"');
    expect(html).not.toContain('data-tab-capsule');
    expect(html).not.toContain('data-tab-thumb');
    expect(html).not.toContain('liquid-tabs-sheet');
    expect(html).not.toContain('data-fluid-press');
    expect(html).not.toContain('data-jelly');
  });

  it('marks the active tab with a 2px ink underline, and the strip carries no icons', () => {
    const html = renderToStaticMarkup(
      <Tabs
        tabs={[
          {
            id: 'a',
            label: 'Alpha',
          },
          {
            id: 'b',
            label: 'Beta',
          },
        ]}
        value="b"
        aria-label="t"
      />,
    );
    // Exactly one item shows the underline (A2: state is never colour alone).
    expect(html.match(/after:opacity-100/g)).toHaveLength(1);
    expect(html.match(/after:opacity-0/g)).toHaveLength(1);
    expect(html).toContain('after:h-0.5');
    expect(html).toContain('after:bg-site-text');
    // The underline no longer fades between tabs: the strip's indicator glides over the change (M8).
    expect(html).not.toContain('after:transition-opacity');
  });

  it('renders one hidden glide indicator per strip, and the active tab keeps its own marker without measurement', () => {
    for (const renderTab of [
      undefined,
      (tab: { id: string }, props: { id: string; className: string; children: ReactNode }) => (
        <a href={`/${tab.id}`} id={props.id} className={props.className}>
          {props.children}
        </a>
      ),
    ]) {
      const html = renderToStaticMarkup(<Tabs tabs={tabs} value="b" aria-label="t" renderTab={renderTab} />);
      // One indicator, first in the strip, decorative, with its three slices and no inline geometry: the server never
      // measures, so the marker the reader sees before any script (and under Still) is the active tab's own.
      expect(html.match(/data-tab-indicator=""/g)).toHaveLength(1);
      expect(html).toMatch(
        /^<(nav|div)[^>]*data-slot="liquid-tabs"[^>]*><span aria-hidden="true" data-tab-indicator="">/,
      );
      expect(html.match(/data-tab-indicator-slice=/g)).toHaveLength(3);
      expect(html).not.toMatch(/data-tab-indicator[^>]*style=/);
      expect(html).not.toContain('data-tab-gliding');
      expect(
        html.match(/data-tab-active="true"[^>]*after:opacity-100|after:opacity-100[^>]*data-tab-active="true"/g),
      ).toHaveLength(1);
    }
  });

  it('glides the app tier thumb on the same indicator, with no framer-motion capsule (L8, M8)', () => {
    const html = renderToStaticMarkup(
      <AppTierContext.Provider value={true}>
        <Tabs tabs={tabs} value="a" aria-label="t" />
      </AppTierContext.Provider>,
    );
    expect(html).toContain('data-tab-indicator');
    // The active tab draws its own thumb at rest, in the server markup.
    expect(html).toMatch(/data-tab-active="true"[^>]*>[\s\S]*?data-tab-thumb/);
    expect(existsSync(join(__dirname, '..', 'tab-capsule.tsx'))).toBe(false);
  });

  it('keeps the raised thumb on a game/app route (L8)', () => {
    const html = renderToStaticMarkup(
      <AppTierContext.Provider value={true}>
        <Tabs tabs={tabs} value="a" aria-label="t" />
      </AppTierContext.Provider>,
    );
    expect(html).toContain('data-tab-appearance="thumb"');
    expect(html).toContain('data-tab-capsule');
    expect(html).toContain('liquid-tabs-sheet');
  });

  it('keeps its ARIA contract in both tiers', () => {
    for (const app of [false, true]) {
      const html = renderToStaticMarkup(
        <AppTierContext.Provider value={app}>
          <Tabs tabs={tabs} value="b" aria-label="t" />
        </AppTierContext.Provider>,
      );
      expect(html).toMatch(/aria-selected="true"[^>]*>[\s\S]*Beta/);
      expect(html.match(/aria-selected="false"/g)).toHaveLength(1);
    }
  });

  it('link mode marks the current route with aria-current and draws the rule underline on the wrapper', () => {
    const html = renderToStaticMarkup(
      <Tabs
        tabs={tabs}
        value="a"
        aria-label="t"
        renderTab={(tab, props) => (
          <a href={`/${tab.id}`} id={props.id} aria-current={props['aria-current']} className={props.className}>
            {props.children}
          </a>
        )}
      />,
    );
    expect(html).toContain('<nav');
    expect(html.match(/aria-current="page"/g)).toHaveLength(1);
    expect(html.match(/after:opacity-100/g)).toHaveLength(1);
    expect(html).not.toContain('data-fluid-press');
  });

  it('lets the label lead with the marker: the led tab takes the active ink at once while the strip glides (M8)', () => {
    const src = readFileSync(join(__dirname, '..', 'tabs.tsx'), 'utf8');
    expect(src).toContain("setAttribute('data-tab-led', '')");
    const css = readFileSync(join(__dirname, '..', '..', '..', 'app', 'globals', 'loader-print-access.css'), 'utf8');
    const start = css.indexOf('/* The label follows the marker (M8)');
    expect(start).toBeGreaterThan(-1);
    const block = css.slice(start, css.indexOf('/* The edge fade', start));
    for (const tier of ['rule', 'thumb']) {
      expect(block).toContain(`[data-tab-appearance='${tier}'][data-tab-gliding] > [data-tab-led]`);
      expect(block).toContain(`[data-tab-appearance='${tier}'][data-tab-gliding]:has(> [data-tab-led])`);
    }
    // A colour transition is main-thread work the commit would hold at its first frame.
    expect(block.match(/transition: none;/g)).toHaveLength(4);
  });
});
