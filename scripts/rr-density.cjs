#!/usr/bin/env node
/**
 * Rebar & Rutabaga density check (owner, 2026-12-17: "never a wall of text", "fill all available space", "minimise
 * plain filled colour", "more images"). A development aid, not a CI gate: it needs the dev server and a browser.
 *
 *   node scripts/rr-density.cjs <url> [width=1280] [height=800] [--out dir] [--still]
 *
 * It walks the whole page a viewport at a time (stepping 0.75 of the height), lets motion settle, and for each stop:
 *  - FLAT: the screenshot cut into 24 px tiles; a tile is flat when its pixels barely vary (no picture, no text, no
 *    shape edge in it). Reports the flat share of the viewport and the largest connected flat region.
 *  - PICS: pictures visibly in the viewport (img, svg image, and elements with a url() background), each counted
 *    once, at least 24 px on a side.
 *  - TEXT: the share of the viewport covered by line boxes of text, and the longest unbroken run of words in one
 *    block (a p, li, dd, blockquote, figcaption or a div holding text directly).
 * It fails a stop that breaks a limit below, and prints a table; screenshots go to --out when given.
 */
const { chromium } = require('playwright');
const path = require('node:path');

const LIMIT = {
  flatShare: 0.12, // at most 12% of a viewport may be flat colour
  flatBlob: 0.05, // no flat region larger than 5% of the viewport
  pics: 6, // at least six pictures in every viewport
  textShare: 0.3, // text line boxes cover at most 30% of a viewport
  run: 45, // no block runs longer than 45 words
};

const args = process.argv.slice(2);
const flag = (n) => {
  const i = args.indexOf(n);
  if (i < 0) return null;
  const v = args[i + 1];
  args.splice(i, 2);
  return v;
};
const out = flag('--out');
const still = args.includes('--still');
const pos = args.filter((a) => !a.startsWith('--'));
const [url, w = '1280', h = '800'] = pos;
if (!url) {
  console.error('usage: node scripts/rr-density.cjs <url> [width] [height] [--out dir] [--still]');
  process.exit(2);
}

(async () => {
  // The repo's Playwright may pin a different browser build than the one installed; fall back to a known binary.
  const browser = await chromium.launch().catch(() => chromium.launch({ executablePath: process.env.RR_CHROME || '/opt/pw-browsers/chromium' }));
  const page = await browser.newPage({ viewport: { width: +w, height: +h } });
  if (still) await page.addInitScript(() => localStorage.setItem('rmh-jelly-motion', 'still'));
  await page.goto(url, { waitUntil: 'networkidle', timeout: 240000 });
  await page.waitForTimeout(3000);
  const total = await page.evaluate(() => document.documentElement.scrollHeight);
  const vh = +h;
  const stops = [];
  for (let y = 0; y < total - vh * 0.25; y += Math.round(vh * 0.75)) stops.push(y);
  const rows = [];
  let failed = 0;
  for (const y of stops) {
    await page.evaluate((yy) => window.scrollTo(0, yy), y);
    await page.waitForTimeout(900);
    // eager-load anything lazy that is now on screen
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    const buf = await page.screenshot();
    if (out) require('node:fs').writeFileSync(path.join(out, `d-${w}-${y}.png`), buf);
    const flat = await page.evaluate(async (b64) => {
      const img = new Image();
      img.src = `data:image/png;base64,${b64}`;
      await img.decode();
      const c = document.createElement('canvas');
      c.width = img.width;
      c.height = img.height;
      const g = c.getContext('2d');
      g.drawImage(img, 0, 0);
      const T = 24 * devicePixelRatio;
      const cols = Math.floor(c.width / T);
      const rowsN = Math.floor(c.height / T);
      const data = g.getImageData(0, 0, c.width, c.height).data;
      const isFlat = new Uint8Array(cols * rowsN);
      for (let ty = 0; ty < rowsN; ty++)
        for (let tx = 0; tx < cols; tx++) {
          let mn = [255, 255, 255];
          let mx = [0, 0, 0];
          for (let py = ty * T; py < (ty + 1) * T; py += 2)
            for (let px = tx * T; px < (tx + 1) * T; px += 2) {
              const i = (py * c.width + px) * 4;
              for (let k = 0; k < 3; k++) {
                const v = data[i + k];
                if (v < mn[k]) mn[k] = v;
                if (v > mx[k]) mx[k] = v;
              }
            }
          isFlat[ty * cols + tx] = Math.max(mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]) < 14 ? 1 : 0;
        }
      let n = 0;
      for (const f of isFlat) n += f;
      // largest 4-connected flat region
      const seen = new Uint8Array(isFlat.length);
      let best = 0;
      for (let s = 0; s < isFlat.length; s++) {
        if (!isFlat[s] || seen[s]) continue;
        let size = 0;
        const st = [s];
        seen[s] = 1;
        while (st.length) {
          const q = st.pop();
          size++;
          const x = q % cols;
          const yy = (q - x) / cols;
          for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
            const nx = x + dx;
            const ny = yy + dy;
            if (nx < 0 || ny < 0 || nx >= cols || ny >= rowsN) continue;
            const j = ny * cols + nx;
            if (isFlat[j] && !seen[j]) {
              seen[j] = 1;
              st.push(j);
            }
          }
        }
        if (size > best) best = size;
      }
      return { share: n / isFlat.length, blob: best / isFlat.length };
    }, buf.toString('base64'));
    const dom = await page.evaluate(({ limitRun }) => {
      const W = innerWidth;
      const H = innerHeight;
      const onScreen = (r) => r.width >= 24 && r.height >= 24 && r.bottom > 0 && r.top < H && r.right > 0 && r.left < W;
      const visible = (el) => {
        const s = getComputedStyle(el);
        return s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > 0.05;
      };
      let pics = 0;
      for (const el of document.querySelectorAll('img, svg image, video, canvas')) {
        if (onScreen(el.getBoundingClientRect()) && visible(el)) pics++;
      }
      for (const el of document.querySelectorAll('body *')) {
        const bg = getComputedStyle(el).backgroundImage;
        if (bg && bg.includes('url(') && onScreen(el.getBoundingClientRect()) && visible(el)) pics++;
      }
      // text cover: line boxes of every text node on screen, on a coarse grid so overlaps count once
      const G = 8;
      const gc = Math.ceil(W / G);
      const grid = new Uint8Array(gc * Math.ceil(H / G));
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      const range = document.createRange();
      let longest = 0;
      let longestText = '';
      const blocks = new Set();
      while (walker.nextNode()) {
        const t = walker.currentNode;
        if (!t.textContent.trim()) continue;
        const p = t.parentElement;
        if (!p || !visible(p) || p.closest('[aria-hidden="true"], script, style, noscript')) continue;
        range.selectNodeContents(t);
        for (const r of range.getClientRects()) {
          if (r.bottom < 0 || r.top > H || r.right < 0 || r.left > W) continue;
          // only words a reader can see: skip a line box whose middle is covered by something else (a pinned stage)
          const cx = Math.min(W - 1, Math.max(0, r.left + r.width / 2));
          const cy = Math.min(H - 1, Math.max(0, r.top + r.height / 2));
          const hit = document.elementFromPoint(cx, cy);
          if (hit && !p.contains(hit) && !hit.contains(p)) continue;
          for (let y = Math.max(0, Math.floor(r.top / G)); y < Math.min(H, r.bottom) / G; y++)
            for (let x = Math.max(0, Math.floor(r.left / G)); x < Math.min(W, r.right) / G; x++) grid[y * gc + x] = 1;
        }
        const block = p.closest('p, li, dd, blockquote, figcaption, td') || p;
        const br = block.getBoundingClientRect();
        if (br.bottom > 0 && br.top < H) blocks.add(block);
      }
      for (const b of blocks) {
        const words = (b.innerText || '').trim().split(/\s+/).filter(Boolean).length;
        if (words > longest) {
          longest = words;
          longestText = (b.innerText || '').trim().slice(0, 60);
        }
      }
      let cov = 0;
      for (const v of grid) cov += v;
      return { pics, textShare: cov / grid.length, run: longest, runText: longestText, limitRun };
    }, { limitRun: LIMIT.run });
    const bad = [];
    if (flat.share > LIMIT.flatShare) bad.push('flat');
    if (flat.blob > LIMIT.flatBlob) bad.push('flat-blob');
    if (dom.pics < LIMIT.pics) bad.push('pics');
    if (dom.textShare > LIMIT.textShare) bad.push('text');
    if (dom.run > LIMIT.run) bad.push(`run "${dom.runText}…"`);
    if (bad.length) failed++;
    rows.push(
      `${String(y).padStart(6)}  flat ${(flat.share * 100).toFixed(0).padStart(3)}%  blob ${(flat.blob * 100).toFixed(1).padStart(4)}%  pics ${String(dom.pics).padStart(3)}  text ${(dom.textShare * 100).toFixed(0).padStart(3)}%  run ${String(dom.run).padStart(3)}  ${bad.length ? 'FAIL ' + bad.join(', ') : 'ok'}`,
    );
  }
  console.log(`${url} at ${w}x${h}, page ${total}px, ${stops.length} stops`);
  console.log(`limits: flat <= ${LIMIT.flatShare * 100}%, flat blob <= ${LIMIT.flatBlob * 100}%, pics >= ${LIMIT.pics}, text <= ${LIMIT.textShare * 100}%, run <= ${LIMIT.run} words`);
  for (const r of rows) console.log(r);
  console.log(failed ? `${failed} of ${stops.length} stops fail` : 'every stop passes');
  await browser.close();
  process.exit(failed ? 1 : 0);
})();
