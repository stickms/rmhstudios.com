/**
 * The Rust controls (web-rs/crates/ui) hold copies of what React computes or lists: the button's class strings and the
 * languages the first-run dialog offers. Each is held to its source here.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { buttonVariants } from '@/components/ui/button';
import { FONT_CATALOGUE } from '@/lib/appearance/fonts';
import { LOCALE_LABELS, LOCALES } from '@/lib/i18n/config';
import { DEFAULT_THEME_TOKENS, lintThemeContrast, themeCssVars, type ThemeTokens } from '@/lib/themes/tokens';
import { cn } from '@/lib/utils';
import { areaFile, areaFiles } from '@/scripts/web-rs/crates.mjs';

const UI = join(import.meta.dirname, '../../../web-rs/crates/ui/src');
const read = (file: string) => readFileSync(join(UI, file), 'utf8');
const page = (path: string) => readFileSync(join(import.meta.dirname, '../../..', path), 'utf8');

/** The text of a `concat!`'s string literals, in order. */
const literals = (code: string) => [...code.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]).join('');

/** `ui/button.rs`: every constant, with `base!(border, gap)` expanded. */
function rustButtons(): Map<string, string> {
  const source = read('ui/button.rs');
  const macro = /concat!\(([\s\S]*?)\n\s*\)\n\s*\};/.exec(source)![1];
  const base = (border: string, gap: string) =>
    literals(macro.replace('$gap', `"${gap}"`).replace('$border', `"${border}"`));
  const constants = /pub const (\w+): &str = concat!\(\s*base!\("([^"]*)", "([^"]*)"\),([\s\S]*?)\n\);/g;
  return new Map([...source.matchAll(constants)].map((m) => [m[1], base(m[2], m[3]) + literals(m[4])]));
}

describe('web-rs controls', () => {
  it('draws each button with the classes React draws', () => {
    const buttons = rustButtons();
    expect(buttons.size).toBeGreaterThan(0);
    for (const [name, classes] of buttons) {
      // `GHOST_ICON_SM` is the ghost variant at the icon-sm size; a name with one part has the other's default.
      const [first, ...rest] = name.toLowerCase().split('_');
      const variant = first as 'default' | 'primary' | 'danger' | 'ghost';
      const size = (rest.join('-') || 'default') as 'default' | 'sm' | 'icon-sm';
      expect(classes, name).toBe(cn(buttonVariants({ variant, size })));
    }
  });

  it('marks each button as one, which is what the kit draws (docs/design/kit.md)', () => {
    const controls = readdirSync(UI, { recursive: true, encoding: 'utf8' })
      .filter((file) => file.endsWith('.rs'))
      .map((file) => ({ file, code: read(file) }));
    const pages = areaFiles('pages').map(({ path }) => ({ file: path, code: page(path) }));
    const bare = [...controls, ...pages]
      .flatMap(({ file, code }) =>
        [...code.matchAll(/<(?:button|a)\b[^<]*?class=(?:crate::ui::)?Variant::[^<]*/g)]
          .filter(([tag]) => !/data-slot[=:]/.test(tag))
          .map(([tag]) => `${file}: ${tag.slice(0, 80)}`),
      );
    expect(bare).toEqual([]);
  });

  it('styles a toast as sonner does', () => {
    expect(read('islands/toast.css')).toBe(
      readFileSync(createRequire(import.meta.url).resolve('sonner/dist/styles.css'), 'utf8'),
    );
  });

  it('offers the languages the site has', () => {
    const list = /const LOCALES[^=]*= \[([\s\S]*?)\];/.exec(read('i18n.rs'))![1];
    const offered = [...list.matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map((m) => [m[1], m[2]]);
    expect(offered).toEqual(LOCALES.map((locale) => [locale, LOCALE_LABELS[locale]]));
  });

  it('offers the fonts the site has', () => {
    const source = page(areaFile('pages', 'settings_appearance.rs'));
    const faces = (name: string) => {
      const list = new RegExp(`const ${name}[^=]*= \\[([\\s\\S]*?)\\];`).exec(source)![1];
      return [...list.matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map((m) => [m[1], m[2]]);
    };
    const theirs = (mono: boolean) =>
      FONT_CATALOGUE.filter((font) => (font.kind === 'mono') === mono).map((f) => [f.id, f.label]);
    expect(faces('TEXT_FACES')).toEqual(theirs(false));
    expect(faces('MONO_FACES')).toEqual(theirs(true));
  });
});

describe('web-rs theme colours', () => {
  it('holds the cases the Rust side checks itself against', () => {
    const cases = JSON.parse(read('calc/theme_cases.json')) as {
      tokens: ThemeTokens;
      vars: unknown;
      issues: unknown;
    }[];
    expect(cases[0].tokens).toEqual(DEFAULT_THEME_TOKENS);
    for (const { tokens, vars, issues } of cases) {
      expect(vars).toEqual(themeCssVars(tokens));
      expect(issues).toEqual(lintThemeContrast(tokens));
    }
  });
});
