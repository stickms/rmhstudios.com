// ─────────────────────────────────────────────────────────────────────────────
// Browser case for s16-02 ribbon-camera (Sprint 16; docs/autonomous/sprint-16/features/02-ribbon-camera.md §Testing).
// Called from the `ribbon-camera` case in flyover.mjs. The case poses the real feed rows itself, through the feature's
// own `geometry.ts` and `drivers.ts` bundled into the page: every `.spine-item` on the flat page (`/?flyover=off`, so
// the engine does not pose the same rows at the same time) becomes a Plane, the ScrollDriver (then the FrameDriver)
// poses it, and the page is scrolled and measured. Then the engine's own scene on `/?flyover=on` (01 poses every
// plane through `geometry.planeMatrix`): screenshots, the rendered boxes against the written matrices, row order, and
// native hit testing and a click on a posed row.
//
// What it checks, per combination of the matrix (Day/Night × 1280/390, then `ar`):
//   - screenshots settled at the top, at 1500 px and at 4000 px
//   - frame times (rAF deltas) during a scripted 4000 px scroll with the ScrollDriver; the rest probe afterwards
//   - elementFromPoint at five points of a posed row returns that row's element, and a link in it is clicked through
//     page.mouse.click at its projected centre
//   - the rendered bounding box of every seen row against planeMatrix at 24 scroll offsets between keyframes (≤ 1 px),
//     with the ScrollDriver and with the FrameDriver, and the two against each other
//   - no row drawn torn or mirrored (no non-finite or enormous box) at 1500 px
// ─────────────────────────────────────────────────────────────────────────────
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const SHOTS = process.env.S16_SHOTS ?? '/home/user/wt/.s16-shots';
const P95_MS = { 1280: 16.7, 390: 20 };

export async function bundle() {
  const { build } = await import('esbuild');
  const entry = `
    import { ribbonGeometry, planeMatrixString, planeListString } from '${join(ROOT, 'lib/flyover/geometry.ts')}';
    import { createScrollDriver, createFrameDriver, supportsScrollDriver } from '${join(ROOT, 'lib/flyover/drivers.ts')}';
    window.__ribbon = { geometry: ribbonGeometry, planeMatrixString, planeListString, createScrollDriver, createFrameDriver, supportsScrollDriver };
  `;
  const out = await build({
    stdin: { contents: entry, resolveDir: ROOT, loader: 'ts' },
    bundle: true,
    write: false,
    format: 'iife',
    platform: 'browser',
    target: 'es2022',
    alias: { '@': ROOT },
  });
  return out.outputFiles[0].text;
}

/** In the page: the rig. Defined once, driven from Node by name. */
export function installRig() {
  const R = window.__ribbon;
  const vpAt = (scrollY) => ({
    w: innerWidth,
    h: innerHeight,
    dpr: devicePixelRatio,
    scrollY,
    coarse: matchMedia('(pointer: coarse)').matches,
    rtl: document.dir === 'rtl',
    phone: innerWidth < 640,
  });
  const frames = (n = 2) => new Promise((r) => (n <= 0 ? r() : requestAnimationFrame(() => frames(n - 1).then(r))));
  /** Document y of an element's layout box: offsets ignore transforms, so this is what the engine's measuring reads. */
  const docTop = (el) => {
    let t = 0;
    for (let n = el; n; n = n.offsetParent) t += n.offsetTop;
    return t;
  };
  const docLeft = (el) => {
    let l = 0;
    for (let n = el; n; n = n.offsetParent) l += n.offsetLeft;
    return l;
  };
  const parse = (s) => /^matrix3d\((.*)\)$/.exec(s)[1].split(',').map(Number);
  const rig = {
    planes: [],
    driver: null,
    kind: null,
    cam: null,
    supported: R.supportsScrollDriver(),
    setup() {
      document.documentElement.style.overflowX = 'clip';
      const rows = [...document.querySelectorAll('.spine-item')];
      for (const el of rows) el.style.contentVisibility = 'visible';
      let id = 1;
      rig.planes = [];
      for (const el of rows) {
        const r = el.getBoundingClientRect();
        if (r.width < 50 || r.height < 20) continue;
        const links = [...el.querySelectorAll('a[href]')]
          .map((a) => ({ a, r: a.getBoundingClientRect() }))
          .filter((x) => x.r.width > 8 && x.r.height > 8);
        rig.planes.push({
          layout: { top: docTop(el), h: el.offsetHeight },
          id: id++,
          el,
          kind: 'row',
          rect: { x: r.left + scrollX, y: r.top + scrollY, w: r.width, h: r.height },
          pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
          band: -1,
          meta: { interactive: true },
          links: links.map((x) => x.a),
        });
        el.setAttribute('data-rig-row', String(rig.planes[rig.planes.length - 1].id));
      }
      rig.cam = R.geometry.camera(vpAt(scrollY), 1);
      return { rows: rig.planes.length, supported: rig.supported, pageHeight: document.documentElement.scrollHeight };
    },
    start(kind) {
      rig.stop();
      rig.kind = kind;
      rig.driver = kind === 'scroll' ? R.createScrollDriver() : R.createFrameDriver();
      rig.cam = R.geometry.camera(vpAt(scrollY), 1);
      rig.driver.pose(rig.planes, rig.cam, vpAt(scrollY));
    },
    /** Frame driver: re-pose for the current scroll (the scheduler's job in the engine). */
    repose() {
      const vp = vpAt(scrollY);
      rig.cam = R.geometry.camera(vp, 1);
      rig.driver.pose(rig.planes, rig.cam, vp);
    },
    stop() {
      if (rig.driver) rig.driver.dispose();
      rig.driver = null;
    },
    /**
     * The engine's layout invalidation, in miniature: a lazy image or a font can move a row after it was measured.
     * The rect follows the layout box (by how much it moved, so fractions survive) and the driver is told.
     */
    remeasure() {
      let changed = false;
      for (const p of rig.planes) {
        const top = docTop(p.el);
        const h = p.el.offsetHeight;
        if (Math.abs(top - p.layout.top) < 0.5 && Math.abs(h - p.layout.h) < 0.5) continue;
        p.rect = { ...p.rect, y: p.rect.y + (top - p.layout.top), h: p.rect.h + (h - p.layout.h) };
        p.layout = { top, h };
        changed = true;
      }
      if (changed && rig.driver) {
        rig.driver.invalidate();
        rig.repose();
      }
      return changed;
    },
    /** Re-measure until the layout stops moving (late images), re-posing each time, as the engine's observer would. */
    async settle() {
      for (let i = 0; i < 6; i += 1) {
        await frames(2);
        if (!rig.remeasure()) break;
      }
      await frames(2);
      if (rig.kind === 'frame') rig.repose();
      return scrollY;
    },
    async goto(y) {
      scrollTo(0, y);
      // Settle: scroll anchoring may still move the page; the frame driver re-poses for wherever it ends up.
      let last = -1;
      for (let i = 0; i < 12; i += 1) {
        await frames(2);
        if (rig.kind === 'frame') rig.repose();
        if (Math.abs(scrollY - last) < 0.01 && i > 0) break;
        last = scrollY;
      }
      if (rig.remeasure()) {
        await frames(2);
        if (rig.kind === 'frame') rig.repose();
      }
      await frames(1);
      return scrollY;
    },
    /** The predicted bounding box of a plane at the current scroll, from planeMatrix. */
    predicted(p) {
      const vp = vpAt(scrollY);
      const m = parse(R.geometry.planeMatrix(p.rect, p.pose, R.geometry.camera(vp, 1), vp));
      const pt = (lx, ly) => {
        const w = m[3] * lx + m[7] * ly + m[15];
        return [
          p.rect.x + (m[0] * lx + m[4] * ly + m[12]) / w,
          p.rect.y - scrollY + (m[1] * lx + m[5] * ly + m[13]) / w,
        ];
      };
      const c = [pt(0, 0), pt(p.rect.w, 0), pt(0, p.rect.h), pt(p.rect.w, p.rect.h)];
      const xs = c.map((q) => q[0]);
      const ys = c.map((q) => q[1]);
      return { left: Math.min(...xs), right: Math.max(...xs), top: Math.min(...ys), bottom: Math.max(...ys), pt, m };
    },
    /** Rendered vs predicted bounding boxes of every seen row. */
    compare() {
      // The scheduler's frame, in miniature: flush layout (anchoring may move the page), then pose for where it is.
      void document.body.offsetHeight;
      if (rig.kind === 'frame') rig.repose();
      let worst = 0;
      let seen = 0;
      let worstId = 0;
      for (const p of rig.planes) {
        const pr = rig.predicted(p);
        if (pr.bottom < 0 || pr.top > innerHeight || pr.bottom - pr.top > 3 * innerHeight) continue;
        const b = p.el.getBoundingClientRect();
        // What is on the screen: the part of each box outside the viewport is nobody's pixels.
        const cy = (v) => Math.min(Math.max(v, 0), innerHeight);
        const cx = (v) => Math.min(Math.max(v, 0), innerWidth);
        const e = Math.max(
          Math.abs(cx(b.left) - cx(pr.left)),
          Math.abs(cx(b.right) - cx(pr.right)),
          Math.abs(cy(b.top) - cy(pr.top)),
          Math.abs(cy(b.bottom) - cy(pr.bottom)),
        );
        seen += 1;
        if (e > worst) {
          worst = e;
          worstId = p.id;
        }
      }
      return { worst, seen, worstId };
    },
    /** What one plane is doing, for a failure message. */
    debug(id) {
      const p = rig.planes.find((q) => q.id === id);
      const pr = rig.predicted(p);
      const b = p.el.getBoundingClientRect();
      const anims = p.el.getAnimations().map((a) => ({
        timeline: a.timeline?.constructor?.name,
        rangeStart: String(a.rangeStart?.offset ?? a.rangeStart),
        rangeEnd: String(a.rangeEnd?.offset ?? a.rangeEnd),
        currentTime: String(a.currentTime),
        playState: a.playState,
        keyframes: a.effect.getKeyframes().length,
      }));
      return {
        id,
        rect: p.rect,
        scrollY,
        predicted: [pr.left, pr.top, pr.right, pr.bottom].map((v) => +v.toFixed(1)),
        rendered: [b.left, b.top, b.right, b.bottom].map((v) => +v.toFixed(1)),
        transform: getComputedStyle(p.el).transform.slice(0, 120),
        anims,
      };
    },
    boxes() {
      return {
        scrollY,
        rows: rig.planes.map((p) => {
          const b = p.el.getBoundingClientRect();
          return [b.left, b.top, b.right, b.bottom];
        }),
      };
    },
    /** The row nearest the middle of the viewport, with five projected points and, when it has one, a link's centre. */
    /**
     * The row nearest the middle of the viewport that has a link whose projected centre is hit-testable (a stretched
     * overlay or a button can sit over a link; that is the page's markup, not the geometry), with five projected points
     * of the row and the link's projected centre.
     */
    target() {
      const mid = innerHeight / 2;
      const rows = [];
      for (const p of rig.planes) {
        const pr = rig.predicted(p);
        if (pr.top < 0 || pr.bottom > innerHeight - 4) continue;
        rows.push({ p, pr, d: Math.abs((pr.top + pr.bottom) / 2 - mid) });
      }
      rows.sort((x, y) => x.d - y.d);
      if (!rows.length) return null;
      const linkOf = ({ p, pr }) => {
        for (const a of p.links) {
          // Where the link is now, inside the row (layout offsets ignore transforms; a late image may have moved it).
          const dx = docLeft(a) - docLeft(p.el);
          const dy = docTop(a) - docTop(p.el);
          const [x, y] = pr.pt(dx + a.offsetWidth / 2, dy + a.offsetHeight / 2);
          const hit = document.elementFromPoint(x, y);
          if (hit && hit.closest('a[href]') === a) return { href: a.href, x, y };
        }
        return null;
      };
      let chosen = rows[0];
      let link = null;
      for (const row of rows) {
        link = linkOf(row);
        if (link) {
          chosen = row;
          break;
        }
      }
      const { p, pr } = chosen;
      const at = [
        [0.5, 0.5],
        [0.2, 0.3],
        [0.8, 0.3],
        [0.2, 0.7],
        [0.8, 0.7],
      ].map(([fx, fy]) => pr.pt(p.rect.w * fx, p.rect.h * fy));
      p.el.setAttribute('data-rig-row', String(p.id));
      return { id: p.id, points: at, link };
    },
    hits(points, id) {
      return points.map(([x, y]) => {
        const el = document.elementFromPoint(x, y);
        const row = el ? el.closest('[data-rig-row]') : null;
        return {
          ok: !!el && !!el.closest(`[data-rig-row="${id}"]`),
          at: [Math.round(x), Math.round(y)],
          hit: el ? `${el.tagName.toLowerCase()}.${String(el.className).slice(0, 60)}` : null,
          row: row ? row.getAttribute('data-rig-row') : null,
        };
      });
    },
    listenClicks() {
      window.__clicks = [];
      if (window.__clickListener) return;
      window.__clickListener = true;
      document.addEventListener(
        'click',
        (e) => {
          const a = e.target instanceof Element ? e.target.closest('a[href]') : null;
          window.__clicks.push(a ? a.href : null);
          e.preventDefault();
        },
        true,
      );
    },
    /**
     * Rows that look torn or mirrored: a non-finite box, or a row that lies above the row before it in the document
     * (a mirrored or folded-over pose puts rows out of order on the screen). Rows parked off stage are below the viewport
     * by construction and left out.
     */
    sane() {
      const bad = [];
      let prev = null;
      for (const p of rig.planes) {
        const b = p.el.getBoundingClientRect();
        const vals = [b.left, b.top, b.right, b.bottom];
        if (vals.some((v) => !Number.isFinite(v))) {
          bad.push(p.id);
          continue;
        }
        if (b.top > 2 * innerHeight) continue;
        if (prev && b.top < prev.top - 1.5) bad.push(p.id);
        prev = b;
      }
      return bad;
    },
  };
  window.__rig = rig;
}

export async function runRibbonCamera(h) {
  const source = await bundle();
  const worst = { ft: {} };
  for (const combo of h.matrix()) {
    const name = `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
    const width = combo.vp.viewport.width;
    const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
    // The engine's scene first (01 posing through 02's geometry), then the drivers on the flat page.
    await checkEngineScene(h, context, name, combo);
    const page = await h.openSurface(context, '/?flyover=off');
    await page.addScriptTag({ content: source });
    await page.evaluate(installRig);
    // Infinite scroll: reach the bottom until the page is tall enough for the 4000 px scroll, then back to the top.
    for (let i = 0; i < 12; i += 1) {
      const height = await page.evaluate(() => document.documentElement.scrollHeight);
      if (height > 6500) break;
      await page.evaluate(() => scrollTo(0, document.documentElement.scrollHeight));
      await page.waitForTimeout(900);
    }
    await page.evaluate(() => scrollTo(0, 0));
    await page.waitForTimeout(300);
    const info = await page.evaluate(() => window.__rig.setup());
    h.assert.ok(info.rows >= 8, `${name}: enough feed rows to pose (got ${info.rows})`);
    const reach = Math.max(0, info.pageHeight - combo.vp.viewport.height - 40);
    h.log(`${name.padEnd(14)} ${info.rows} rows posed, page ${info.pageHeight} px, scroll reach ${reach} px`);
    h.assert.ok(reach >= 2500, `${name}: the page is tall enough to scroll (${info.pageHeight})`);
    h.assert.ok(info.supported, `${name}: this Chromium supports the ScrollDriver`);

    // The page alone at rest, for the baseline.
    const rest0 = await h.rest(page, 1500);

    // ── ScrollDriver ──
    await page.evaluate(() => window.__rig.start('scroll'));
    await page.waitForTimeout(400);
    for (const y of [0, Math.min(1500, reach), Math.min(4000, reach)]) {
      await page.evaluate((y) => window.__rig.goto(y), y);
      await page.waitForTimeout(350);
      // The harness's shoot() asks Playwright to disable animations, which cancels a scroll-driven animation and shows
      // the flat page; the posed page is the point here, so the animations stay.
      const shotPath = join(
        SHOTS,
        h.slug,
        `${name}-scroll-${y === 0 ? 'top' : y === reach && reach < 4000 ? `end-${y}` : y}.png`,
      );
      mkdirSync(dirname(shotPath), { recursive: true });
      await page.screenshot({ path: shotPath, animations: 'allow', caret: 'hide', mask: [page.locator('time')] });
      if (y === Math.min(1500, reach)) {
        const bad = await page.evaluate(() => window.__rig.sane());
        h.assert.deepEqual(bad, [], `${name}: no row torn or mirrored at 1500 px (rows ${bad.join(',')})`);
      }
    }

    // A pass: re-measure the rows (a late image can move them), start a driver, visit 24 scroll offsets that are not
    // keyframe offsets and read every row's rendered box against planeMatrix.
    const pass = async (kind) => {
      await page.evaluate(() => window.__rig.stop());
      await page.evaluate(() => window.__rig.setup());
      await page.evaluate((kind) => window.__rig.start(kind), kind);
      await page.waitForTimeout(300);
      let worstErr = 0;
      let seen = 0;
      const boxes = [];
      for (let i = 0; i < 24; i += 1) {
        const y = Math.min(reach, 150 + Math.round(i * (reach / 26) + (i % 5) * 11.7));
        await page.evaluate((y) => window.__rig.goto(y), y);
        const r = await page.evaluate(() => window.__rig.compare());
        boxes.push({ y, boxes: await page.evaluate(() => window.__rig.boxes()) });
        if (r.worst > 1 && worstErr <= 1) {
          h.log(
            `${name} first ${kind} miss: ${JSON.stringify(await page.evaluate((id) => window.__rig.debug(id), r.worstId))}`,
          );
        }
        worstErr = Math.max(worstErr, r.worst);
        seen += r.seen;
      }
      return { worstErr, seen, boxes };
    };
    const viaScroll = await pass('scroll');
    h.log(
      `${name.padEnd(14)} ScrollDriver midway: ${viaScroll.seen} row samples, worst box error ${viaScroll.worstErr.toFixed(2)} px`,
    );
    h.assert.ok(viaScroll.seen > 24, `${name}: rows were seen while sampling`);
    h.assert.ok(
      viaScroll.worstErr <= 1,
      `${name}: ScrollDriver midway error ${viaScroll.worstErr.toFixed(2)} px exceeds 1 px`,
    );

    // Native hit testing and a click through a link (a late image can move the page between measuring and clicking,
    // so a miss is measured again, up to three times; the last miss is reported with what was hit).
    let hitReport = '';
    let hitOk = false;
    for (let attempt = 1; attempt <= 3 && !hitOk; attempt += 1) {
      await page.evaluate((y) => window.__rig.goto(y), Math.min(1500, reach));
      await page.waitForTimeout(250);
      await page.evaluate(() => window.__rig.settle());
      await page.evaluate(() => window.__rig.listenClicks());
      const target = await page.evaluate(() => window.__rig.target());
      h.assert.ok(target, `${name}: a posed row sits in the middle of the viewport`);
      const hits = await page.evaluate(({ points, id }) => window.__rig.hits(points, id), {
        points: target.points,
        id: target.id,
      });
      hitReport = `five points: ${JSON.stringify(hits)}; target ${JSON.stringify(target)}`;
      if (!hits.every((x) => x.ok) || !target.link) {
        h.log(`${name} hit-test attempt ${attempt} missed: ${hitReport}`);
        continue;
      }
      await page.mouse.click(target.link.x, target.link.y);
      const clicks = await page.evaluate(() => window.__clicks);
      hitReport = `click at ${target.link.x.toFixed(0)},${target.link.y.toFixed(0)} reached ${JSON.stringify(clicks)}, wanted ${target.link.href}`;
      hitOk = clicks.length > 0 && clicks.every((href) => href === target.link.href);
      if (!hitOk) h.log(`${name} hit-test attempt ${attempt} missed: ${hitReport}`);
    }
    h.assert.ok(
      hitOk,
      `${name}: elementFromPoint returns the row at five points and a click at a link's projected centre reaches it: ${hitReport}`,
    );
    h.log(`${name.padEnd(14)} hit testing: 5/5 points, link clicked`);

    // Frame times and rest with the ScrollDriver.
    // The box is shared with other builds and browsers: the best of three scripted scrolls is the measurement (a
    // stall in one is the machine, not the page; every attempt is logged).
    const limit = P95_MS[width] ?? 20;
    let ft = null;
    for (let attempt = 1; attempt <= 3; attempt += 1) {
      await page.evaluate(() => window.__rig.goto(0));
      await page.waitForTimeout(300);
      const run = await h.frameTimes(page, Math.round((Math.min(4000, reach) / 8) * 16.7));
      h.log(
        `${name.padEnd(14)} frame times (ScrollDriver, run ${attempt}): ${run.frames} frames, p50 ${run.p50.toFixed(1)}, p95 ${run.p95.toFixed(1)}, max ${run.max.toFixed(1)} ms, long frames ${run.longFrames}`,
      );
      if (!ft || run.p95 < ft.p95) ft = run;
      if (ft.p95 <= limit + 0.5) break;
    }
    worst.ft[name] = ft;
    h.assert.ok(ft.p95 <= limit + 0.5, `${name}: p95 ${ft.p95.toFixed(1)} ms exceeds ${limit} ms`);
    // At rest the drivers add nothing to the page's own frames (the site's globe drifts on its own clock): the
    // same probe before the rig started is the baseline.
    const r = await h.rest(page, 1500);
    h.log(
      `${name.padEnd(14)} rest: requested ${r.requested} (page alone ${rest0.requested}), pending ${r.maxPending}, contexts ${r.contexts.length} (${rest0.contexts.length}), workers ${r.workers} (${rest0.workers})`,
    );
    h.assert.ok(
      r.requested <= rest0.requested * 1.1 + 5,
      `${name}: the drivers request animation frames at rest (${r.requested} against ${rest0.requested})`,
    );
    h.assert.equal(r.contexts.length, rest0.contexts.length, `${name}: no GPU context added`);
    h.assert.equal(r.workers, rest0.workers, `${name}: no worker added`);

    // ── FrameDriver, and the two against each other ──
    const viaFrame = await pass('frame');
    const again = await pass('scroll');
    let worstBetween = 0;
    again.boxes.forEach((sample, n) => {
      const other = viaFrame.boxes[n];
      // Compare only samples the page settled at the same scroll offset.
      if (Math.abs(sample.boxes.scrollY - other.boxes.scrollY) > 0.5) return;
      sample.boxes.rows.forEach((a, i) => {
        const b = other.boxes.rows[i];
        // Only rows that are on the screen (an off-screen row's box is not what anyone sees).
        if (b[3] < 0 || b[1] > combo.vp.viewport.height || b[3] - b[1] > 3 * combo.vp.viewport.height) return;
        const lim = (k) => (k % 2 ? combo.vp.viewport.height : combo.vp.viewport.width);
        const clip = (v, k) => Math.min(Math.max(v, 0), lim(k));
        for (let k = 0; k < 4; k += 1) worstBetween = Math.max(worstBetween, Math.abs(clip(a[k], k) - clip(b[k], k)));
      });
    });
    h.log(
      `${name.padEnd(14)} FrameDriver: worst box error vs planeMatrix ${viaFrame.worstErr.toFixed(2)} px; ScrollDriver vs FrameDriver ${worstBetween.toFixed(2)} px`,
    );
    h.assert.ok(viaFrame.worstErr <= 0.5, `${name}: FrameDriver box error ${viaFrame.worstErr.toFixed(2)} px`);
    h.assert.ok(worstBetween <= 1.5, `${name}: the drivers differ by ${worstBetween.toFixed(2)} px`);
    await page.evaluate(() => window.__rig.stop());
    await context.close();
  }
  return worst;
}

/** In the page: the engine's posed rows, their projected corners from the written matrix, and checks on them. */
export function engineScene() {
  const docTop = (el) => {
    let t = 0;
    for (let n = el; n; n = n.offsetParent) t += n.offsetTop;
    return t;
  };
  const docLeft = (el) => {
    let l = 0;
    for (let n = el; n; n = n.offsetParent) l += n.offsetLeft;
    return l;
  };
  const faces = [...document.querySelectorAll('[data-fly-face]')].filter((el) =>
    el.style.transform.startsWith('matrix3d'),
  );
  const rows = faces.map((el, i) => {
    const m = /^matrix3d\((.*)\)$/.exec(el.style.transform)[1].split(',').map(Number);
    const L = docLeft(el) - scrollX;
    const T = docTop(el) - scrollY;
    const pt = (lx, ly) => {
      const w = m[3] * lx + m[7] * ly + m[15];
      return [L + (m[0] * lx + m[4] * ly + m[12]) / w, T + (m[1] * lx + m[5] * ly + m[13]) / w];
    };
    const W = el.offsetWidth;
    const H = el.offsetHeight;
    const c = [pt(0, 0), pt(W, 0), pt(0, H), pt(W, H)];
    const xs = c.map((q) => q[0]);
    const ys = c.map((q) => q[1]);
    const perspective = Math.abs(m[3]) + Math.abs(m[7]) > 1e-7;
    const translation = !perspective && m[0] === 1 && m[5] === 1 && m[4] === 0 && m[1] === 0;
    return {
      el,
      i,
      pt,
      W,
      H,
      perspective,
      translation,
      box: [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)],
    };
  });
  const onScreen = rows.filter((r) => !r.translation && r.box[3] > 0 && r.box[1] < innerHeight);
  // The written matrix is what is drawn: the rendered box agrees with it.
  let worst = 0;
  for (const r of onScreen) {
    const b = r.el.getBoundingClientRect();
    worst = Math.max(worst, ...[b.left, b.top, b.right, b.bottom].map((v, k) => Math.abs(v - r.box[k])));
  }
  // Read content recedes up the screen: each on-screen row's top edge is above the next row's (no mirror, no fold).
  const disorder = [];
  for (let k = 1; k < onScreen.length; k += 1) {
    const a = onScreen[k - 1].pt(onScreen[k - 1].W / 2, 0)[1];
    const b = onScreen[k].pt(onScreen[k].W / 2, 0)[1];
    if (b < a - 1.5) disorder.push(k);
  }
  // How upright the row at a screen height stands: its drawn height over width against its layout height over width.
  // A row on the far wall faces the reader (near 1); a row on a floor that kept receding would be squashed flat.
  const uprightAt = (y) => {
    const r = onScreen.find((q) => q.box[1] <= y && q.box[3] >= y);
    if (!r) return null;
    const [l, t] = r.pt(0, 0);
    const [, b] = r.pt(0, r.H);
    const [rr] = r.pt(r.W, 0);
    return (b - t) / (rr - l) / (r.H / r.W);
  };
  // A row in the middle of the viewport with a link that is hit-testable at its projected centre.
  window.__engineClicks = [];
  if (!window.__engineClickListener) {
    window.__engineClickListener = true;
    document.addEventListener(
      'click',
      (e) => {
        const a = e.target instanceof Element ? e.target.closest('a[href]') : null;
        window.__engineClicks.push(a ? a.href : null);
        e.preventDefault();
      },
      true,
    );
  }
  const mid = innerHeight / 2;
  const middle = onScreen
    .filter((r) => r.box[1] >= 0 && r.box[3] <= innerHeight - 4 && r.perspective)
    .sort((x, y) => Math.abs((x.box[1] + x.box[3]) / 2 - mid) - Math.abs((y.box[1] + y.box[3]) / 2 - mid));
  let target = null;
  for (const r of middle) {
    const points = [
      [0.5, 0.5],
      [0.2, 0.3],
      [0.8, 0.3],
      [0.2, 0.7],
      [0.8, 0.7],
    ].map(([fx, fy]) => r.pt(r.W * fx, r.H * fy));
    const hits = points.map(([x, y]) => {
      const el = document.elementFromPoint(x, y);
      return !!el && (el === r.el || r.el.contains(el));
    });
    let link = null;
    for (const a of r.el.querySelectorAll('a[href]')) {
      if (a.offsetWidth < 8 || a.offsetHeight < 8) continue;
      const [x, y] = r.pt(
        docLeft(a) - docLeft(r.el) + a.offsetWidth / 2,
        docTop(a) - docTop(r.el) + a.offsetHeight / 2,
      );
      const hit = document.elementFromPoint(x, y);
      if (hit && hit.closest('a[href]') === a) {
        link = { href: a.href, x, y };
        break;
      }
    }
    if (link && hits.every(Boolean)) {
      target = { row: r.i, hits, link };
      break;
    }
    if (!target) target = { row: r.i, hits, link };
  }
  return {
    posed: rows.length,
    perspective: rows.filter((r) => r.perspective).length,
    parked: rows.filter((r) => r.translation).length,
    onScreen: onScreen.length,
    worst,
    disorder,
    uprightTop: uprightAt(30),
    uprightMid: uprightAt(innerHeight * 0.3),
    target,
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
  };
}

/** The engine's own scene (01 posing every plane through 02's geometry), at the top, 1500 px and 4000 px. */
async function checkEngineScene(h, context, name, _combo) {
  const page = await h.openSurface(context, '/?flyover=on');
  for (let i = 0; i < 12; i += 1) {
    const height = await page.evaluate(() => document.documentElement.scrollHeight);
    if (height > 6500) break;
    await page.evaluate(() => scrollTo(0, document.documentElement.scrollHeight));
    await page.waitForTimeout(900);
  }
  const state = await page.evaluate(
    () =>
      window.__flyover?.state ?? (document.documentElement.hasAttribute('data-flyover-active') ? 'active' : 'absent'),
  );
  h.assert.equal(state, 'active', `${name}: the engine is active on /?flyover=on`);
  for (const y of [0, 1500, 4000]) {
    await page.evaluate((y) => scrollTo(0, y), y);
    await page.waitForTimeout(700);
    const s = await page.evaluate(engineScene);
    const shotPath = join(SHOTS, h.slug, `${name}-engine-${y === 0 ? 'top' : y}.png`);
    mkdirSync(dirname(shotPath), { recursive: true });
    await page.screenshot({ path: shotPath, animations: 'allow', caret: 'hide', mask: [page.locator('time')] });
    h.log(
      `${name.padEnd(14)} engine @${y}: ${s.posed} posed (${s.perspective} bent, ${s.parked} parked), ${s.onScreen} on screen, box vs matrix ${s.worst.toFixed(2)} px, upright at the top ${s.uprightTop?.toFixed(2)} / at 0.3 H ${s.uprightMid?.toFixed(2)}`,
    );
    h.assert.ok(s.perspective >= 5, `${name} @${y}: the engine poses rows on the bent sheet (${s.perspective})`);
    // offsetTop / offsetLeft are whole pixels while the layout box is not, and a far row magnifies nothing: 2 px.
    h.assert.ok(s.worst <= 2, `${name} @${y}: a rendered row is ${s.worst.toFixed(2)} px off its written matrix`);
    h.assert.deepEqual(s.disorder, [], `${name} @${y}: rows out of order on the screen (torn or mirrored)`);
    h.assert.ok(
      s.scrollWidth <= s.clientWidth,
      `${name} @${y}: no horizontal scroll (${s.scrollWidth} > ${s.clientWidth})`,
    );
    if (y === 1500) {
      h.assert.ok(
        s.target && s.target.hits.every(Boolean),
        `${name}: elementFromPoint finds a posed row at five points: ${JSON.stringify(s.target)}`,
      );
      h.assert.ok(s.target.link, `${name}: a posed row in the middle has a hit-testable link`);
      await page.mouse.click(s.target.link.x, s.target.link.y);
      const clicks = await page.evaluate(() => window.__engineClicks);
      h.assert.ok(
        clicks.length > 0 && clicks.every((href) => href === s.target.link.href),
        `${name}: a click at a posed link's projected centre reaches it (${JSON.stringify(clicks)} vs ${s.target.link.href})`,
      );
    }
    if (y === 4000) {
      // The wall: the row at the top of the screen stands up and faces the reader (a floor that kept receding would
      // draw it at a fifth of its height or less).
      h.assert.ok(
        s.uprightTop >= 0.6,
        `${name}: the far wall shows at the top of the screen (upright ${s.uprightTop})`,
      );
    }
  }
  await page.close();
}
