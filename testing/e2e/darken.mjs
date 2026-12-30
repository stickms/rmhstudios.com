/**
 * A stand-in for an extension that darkens light pages, for `page.addInitScript`. Like the real ones it leaves a dark page
 * alone, works out dark colours for a light one from what the page's elements look like, writes them down as a sheet of
 * its own over everything, and does not touch what is drawn.
 */
export function darken() {
  const parts = (colour) => (colour.match(/-?[\d.]+(?:e-?\d+)?/g) ?? []).map(Number);
  const light = (colour) => {
    const [a = 0, b = 0, c = 0, d] = parts(colour);
    if (d === 0 || !colour) return null;
    return colour.startsWith('okl') ? a : (0.3 * a + 0.59 * b + 0.11 * c) / (colour.startsWith('color(') ? 1 : 255);
  };
  const run = () => {
    if (light(getComputedStyle(document.body).backgroundColor) < 0.5) return;
    const rules = ['html,body{background-color:rgb(43,63,86)!important}'];
    const seen = new Set();
    for (const el of document.querySelectorAll('body *:not(svg *)')) {
      const name = [...el.classList].map((one) => `.${CSS.escape(one)}`).join('');
      if (!name || seen.has(name)) continue;
      seen.add(name);
      const { backgroundColor, color } = getComputedStyle(el);
      if (light(backgroundColor) > 0.5) rules.push(`${name}{background-color:rgb(84,84,84)!important}`);
      if (light(color) < 0.5) rules.push(`${name}{color:rgb(216,212,207)!important}`);
    }
    const sheet = document.createElement('style');
    sheet.className = 'an-extension';
    sheet.textContent = rules.join('\n');
    document.head.append(sheet);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', run);
  else run();
}
