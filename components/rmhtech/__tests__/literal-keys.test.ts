// @vitest-environment node
import { readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const here = (p: string) => new URL(p, import.meta.url);

describe('no dynamic i18n keys', () => {
  const files = [
    ...readdirSync(here('../pages/')).map((f) => `../pages/${f}`),
    '../shared.tsx',
    '../models.ts',
    '../SimulationFigures.tsx',
    '../simulations.ts',
  ];
  it.each(files)('%s passes only literal keys to t()', (f) => {
    const src = readFileSync(here(f), 'utf8');
    expect(src).not.toMatch(/\bt\(\s*[`$a-z]/);
  });
});

describe('param routes remount per id', () => {
  it.each([
    ['models/$model.tsx', 'ModelPage'],
    ['simulations/$simulation.tsx', 'SimulationPage'],
  ])('%s keys the page by id', (f, page) => {
    const src = readFileSync(here(`../../../app/routes/adaptive-intelligence/${f}`), 'utf8');
    expect(src).toMatch(new RegExp(`<${page} key=\\{id\\}`));
  });
});
