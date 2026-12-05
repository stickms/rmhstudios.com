/**
 * Screenshots and asserts the "People like you" section at phone and desktop widths (owner 2026-12-01: mobile friendly).
 * It renders `FlowsView` to static HTML with the real med schools stylesheets (no app server, no database) and drives
 * Chromium at 390 and 1280 wide, light and dark, plus RTL. Checks per shot: no sideways scroll, every row at least 44px
 * tall, every text at least 12px as drawn (SVG text scaled by its transform), the Sankey hidden under 600px and shown
 * from it, and the card scrolls inside itself when it holds more than fits.
 *
 *   pnpm exec tsx scripts/medschools/shot-flows.tsx [outDir]
 */
import { mkdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import React from 'react';
import { renderToString } from 'react-dom/server';
import { createInstance } from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import type { FlowsViewData } from '../../features/medschools/ui/FlowsSection';

// tsx compiles the feature's files with the classic JSX runtime: give them `React`, then load them.
(globalThis as { React?: unknown }).React = React;

const require = createRequire(import.meta.url);
const { chromium } = require('playwright') as typeof import('playwright');

const OUT = process.argv[2] ?? '/tmp/medschools-flow-shots';
mkdirSync(OUT, { recursive: true });

const names = [
  'Yale School of Medicine',
  'Icahn School of Medicine at Mount Sinai',
  'Duke University School of Medicine',
  'Perelman School of Medicine at the University of Pennsylvania',
  'NYU Grossman School of Medicine',
  'Harvard Medical School',
  'Johns Hopkins University School of Medicine',
  'Columbia Vagelos College of Physicians and Surgeons',
  'Stanford University School of Medicine',
  'Washington University School of Medicine in St. Louis',
  'Emory University School of Medicine',
  'Boston University Chobanian and Avedisian School of Medicine',
];
const data: FlowsViewData = {
  cycleYear: 2027,
  base: 30,
  mode: 'you',
  basis: ['schools', 'program', 'timing', 'stats'],
  edges: names.map((name, i) => ({
    slug: `s${i}`,
    name,
    people: Math.max(3, 24 - i * 2),
    pct: Math.max(10, 80 - i * 6),
    medianGapDays: i % 3 === 0 ? 9 : i % 3 === 1 ? -3 : 0,
  })),
  weeks: [
    { weekStart: '2027-09-27', people: 5 },
    { weekStart: '2027-10-04', people: 14 },
    { weekStart: '2027-10-11', people: 9 },
  ],
  outcomes: [
    { eventType: 'ACCEPTANCE', people: 10, pct: 33 },
    { eventType: 'WAITLIST', people: 5, pct: 17 },
  ],
};

const css = [
  'components/shared/app-theme.css',
  'features/medschools/ui/medschools/palette.css',
  'features/medschools/ui/medschools/frame-controls.css',
  'features/medschools/ui/medschools/panels-school.css',
  'features/medschools/ui/medschools/sections-charts.css',
  'features/medschools/ui/medschools/fields.css',
]
  .map((f) => readFileSync(f, 'utf8').replace(/@import[^;]+;/g, ''))
  .join('\n');

async function markup(): Promise<string> {
  const { FlowsView } = await import('../../features/medschools/ui/FlowsSection');
  const i18n = createInstance();
  await i18n
    .use(initReactI18next)
    .init({ lng: 'en', fallbackLng: 'en', resources: {}, interpolation: { escapeValue: false } });
  return renderToString(
    <I18nextProvider i18n={i18n}>
      <FlowsView data={data} />
    </I18nextProvider>,
  );
}

const page = (body: string, dark: boolean, rtl: boolean): string =>
  `<!doctype html><html lang="${rtl ? 'ar' : 'en'}" dir="${rtl ? 'rtl' : 'ltr'}" ${dark ? 'data-app-dark="1"' : 'data-app-dark="0"'}>
<head><meta name="viewport" content="width=device-width,initial-scale=1"><style>${css}</style>
<style>body{margin:0;font:16px/1.5 system-ui,sans-serif}.frame{padding:16px;background:var(--app-bg);color:var(--app-text);min-height:100vh}</style></head>
<body><div class="app-theme medapp-theme frame">${body}</div></body></html>`;

interface Result {
  name: string;
  problems: string[];
}

async function main() {
  const body = await markup();
  // The repo pins its own Playwright; CHROMIUM_PATH points at an installed Chromium when its bundled one is absent.
  const executablePath = process.env.CHROMIUM_PATH;
  const browser = await chromium.launch(executablePath ? { executablePath } : {});
  const results: Result[] = [];
  for (const [w, h] of [
    [390, 844],
    [1280, 900],
  ] as const) {
    for (const [dark, rtl] of [
      [false, false],
      [true, false],
      [false, true],
    ] as const) {
      const name = `${w}-${dark ? 'night' : 'day'}${rtl ? '-rtl' : ''}`;
      const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 2 });
      const p = await ctx.newPage();
      await p.setContent(page(body, dark, rtl));
      await p.screenshot({ path: join(OUT, `${name}.png`), fullPage: true });
      const m = await p.evaluate((vw) => {
        const root = document.documentElement;
        const rows = [...document.querySelectorAll<HTMLElement>('.medapp-flowrow')].map(
          (r) => r.getBoundingClientRect().height,
        );
        const small: string[] = [];
        for (const el of document.querySelectorAll<HTMLElement>('.medapp-flowsection *')) {
          if (!el.childNodes.length || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent?.trim()))
            continue;
          const cs = getComputedStyle(el);
          if (cs.display === 'none') continue;
          let size = parseFloat(cs.fontSize);
          if (el instanceof SVGGraphicsElement) {
            const ctm = el.getScreenCTM();
            if (ctm) size *= ctm.a;
          }
          if (size < 12 - 0.01) small.push(`${el.textContent?.trim().slice(0, 24)} ${size.toFixed(1)}px`);
        }
        // Each Sankey label must start where its node ends: under dir=rtl a start-anchored SVG text would run back over the bands.
        const overlap: string[] = [];
        for (const g of document.querySelectorAll('.medapp-flow g')) {
          const node = g.querySelector('rect');
          const label = g.querySelector('text');
          if (!node || !label || getComputedStyle(g.closest('svg')!).display === 'none') continue;
          if (label.getBoundingClientRect().left < node.getBoundingClientRect().right - 1)
            overlap.push(label.textContent?.slice(0, 20) ?? '');
        }
        const svg = document.querySelector<SVGElement>('.medapp-flow');
        const card = document.querySelector<HTMLElement>('.medapp-flowcard');
        return {
          overflowX: root.scrollWidth > vw,
          minRow: rows.length ? Math.min(...rows) : null,
          small,
          overlap,
          svgShown: svg ? getComputedStyle(svg).display !== 'none' : false,
          cardScrolls: card ? card.scrollHeight > card.clientHeight + 1 : false,
          cardMax: card ? card.clientHeight : null,
        };
      }, w);
      const problems: string[] = [];
      if (m.overflowX) problems.push('page scrolls sideways');
      if (m.minRow !== null && m.minRow < 43.5) problems.push(`a row is ${m.minRow.toFixed(1)}px tall`);
      if (m.small.length) problems.push(`text under 12px: ${m.small.slice(0, 3).join('; ')}`);
      if (m.overlap.length) problems.push(`Sankey labels run over their bands: ${m.overlap.slice(0, 2).join('; ')}`);
      if (w < 600 && m.svgShown) problems.push('the Sankey is drawn on a phone');
      if (w >= 600 && !m.svgShown) problems.push('the Sankey is missing');
      if (!m.cardScrolls) problems.push('the card does not scroll with 12 rows');
      if (m.cardMax !== null && m.cardMax > Math.min(24 * 16, 0.6 * h) + 1)
        problems.push(`the card is ${m.cardMax}px tall`);
      results.push({ name, problems });
      await ctx.close();
    }
  }
  await browser.close();
  for (const r of results)
    console.log(
      `${r.problems.length ? 'FAIL' : 'ok  '} ${r.name}${r.problems.length ? `: ${r.problems.join(' | ')}` : ''}`,
    );
  console.log(`screenshots in ${OUT}`);
  if (results.some((r) => r.problems.length)) process.exit(1);
}

void main();
