/**
 * Something else that darkens pages: an extension that writes its own colours over a light page. It reaches the page's
 * plain colours and not what is drawn, so the ground stops at a hard edge and words lose their contrast. This notices it
 * and gives the reader our own Night, which leaves nothing to darken. The reader's saved choice is not touched, and a
 * theme picked by hand stays (./night-key.ts).
 *
 * Safari's own Adaptive Dark Mode cannot be noticed (a script reads the page's own colours) and need not be: it leaves
 * alone a page that says it has a dark theme (`color-scheme` in the head).
 *
 * Cost: the body's colour is read once after the first paint, and again when it changes. The browser says when: a sheet
 * that arrives, from wherever, starts a transition on an unseen element. Nothing is polled.
 */
import { readJson, readString, writeString } from '@/lib/core/persist';
import { NIGHT_FOR, NIGHT_KEY, nightForNow } from './night-key';

let root: HTMLElement;
let probe: HTMLElement | undefined;

/** How light a computed colour is, 0 to 1. Good enough to tell a light ground from a dark one. */
export function lightness(colour: string): number {
  const [a = 0, b = 0, c = 0] = (colour.match(/-?[\d.]+(?:e-?\d+)?/g) ?? []).map(Number);
  if (/^okl/.test(colour)) return a;
  if (/^l/.test(colour)) return a / 100;
  const luma = 0.3 * a + 0.59 * b + 0.11 * c;
  return colour.startsWith('color(') ? luma : luma / 255;
}

type Rule = { selectorText?: string; style?: Pick<CSSStyleDeclaration, 'getPropertyValue'> };

/** Whether a sheet paints the page's ground with a colour that is not one of ours. */
export function paintsGround(rules: Iterable<Rule>): boolean {
  for (const { selectorText, style } of rules) {
    const colour = style?.getPropertyValue('background-color');
    if (!colour || /\(--(?:ground|site)/.test(colour) || !selectorText) continue;
    if (selectorText.split(',').some((one) => /(?:^|[\s>])(?:\*|html|body|:root)(?![\w-])[^\s>+~]*$/.test(one.trim())))
      return true;
  }
  return false;
}

/** The sheets that do. One with an address is a file of ours, or not ours to read, and a first visit has ours in the page. */
function foreign(): CSSStyleSheet[] {
  return [...document.styleSheets, ...(document.adoptedStyleSheets ?? [])].filter((sheet) => {
    try {
      const from = sheet.ownerNode as HTMLElement | null;
      if (sheet.disabled || sheet.href || from?.matches?.('[data-rmh-css],[data-sheet]')) return false;
      return paintsGround(sheet.cssRules as unknown as Iterable<Rule>);
    } catch {
      return false;
    }
  });
}

/** Night on this page, as the script in the head puts it on the next (lib/prepaint/theme.ts). */
function night(): void {
  writeString(NIGHT_KEY, String(Date.now() + NIGHT_FOR));
  // The key is the store's (stores/themeStore.ts), which a page drawn by Rust does not load.
  const worn = readJson<{ vars?: object } | null>('rmh-user-theme', null);
  for (const name in worn?.vars) root.style.removeProperty(name);
  root.removeAttribute('data-user-theme');
  root.classList.add('style-graphite');
  root.style.colorScheme = 'dark';
  root.style.backgroundColor = getComputedStyle(root).getPropertyValue('--site-bg');
}

let turns = 0;
/** What stands behind every page (`--bar` on one whose first screen has another colour); one with no ground of its own has
 *  the theme's. */
const GROUND = 'var(--bar,var(--ground,var(--site-bg)))';
const CLEAR = /^transparent$|[,/] ?0\)$/;

function look(): void {
  // An app has colours of its own.
  if (!probe || root.classList.contains('app-route') || matchMedia('(forced-colors: active)').matches) return;
  const is = (): string => {
    const [body, behind] = [document.body, root].map((el) => getComputedStyle(el).backgroundColor);
    return CLEAR.test(body!) ? behind! : body!;
  };
  const right = (): string => getComputedStyle(probe!).color;
  const seen = is();
  // The browser's own chrome takes the page's ground: the script in the head only knew the plain one. iOS has no such tag.
  const bar = document.querySelector<HTMLMetaElement>('meta[name="theme-color"][data-rmh-theme]');
  if (bar && bar.content !== right()) bar.content = right();
  if (seen === right() || turns > 9) return;
  const sheets = foreign();
  const darkened = root.style.colorScheme.includes('light') && lightness(seen) < 0.5 && lightness(right()) > 0.5;
  if (!sheets.length && !darkened && !nightForNow()) return;
  turns += 1;
  for (const sheet of sheets) sheet.disabled = true;
  if (darkened && -Number(readString(NIGHT_KEY)) < Date.now()) night();
  // One that cannot be reached: what lies behind and past the drawing is the drawing's colour all the same.
  if (is() !== right())
    for (const el of [root, document.body]) el.style.setProperty('background-color', GROUND, 'important');
  if (bar) bar.content = right();
  // Whoever keeps a copy of the look (Providers, Settings) reads it again.
  dispatchEvent(new Event('rmh:appearance'));
}

export function watchOverpaint(): void {
  if (probe) return;
  root = document.documentElement;
  probe = document.createElement('i');
  probe.setAttribute('aria-hidden', 'true');
  // The router leaves it where it is (web-rs/crates/client/pages.js).
  probe.dataset.rmhStays = '';
  // The body's colour, as it is; and as it has to be. `!important` here is above any sheet's.
  probe.style.cssText = `position:absolute!important;visibility:hidden!important;background-color:inherit!important;color:${GROUND}!important;transition:background-color 1ms!important`;
  document.body.append(probe);
  probe.addEventListener('transitionrun', look);
  requestAnimationFrame(() => setTimeout(look));
}
