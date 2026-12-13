/**
 * The memorial portrait, assembled in silico: a few thousand "neurons" (halftone dots, one per cell of the photograph,
 * sized by how dark the cell is) fly in from a loose cloud in three dimensions, turn to face the reader and settle into
 * the portrait; the photograph then develops beneath them and the dots dissolve. One run per mount, about 4.2s, then the
 * loop ends and the canvas is gone: the page keeps the photograph.
 *
 * Cost: up to 6,480 dots (72 columns; 48 columns, about 2,900 dots, on a low-end device), one path and one fill a
 * frame, nothing allocated per frame (typed arrays, sized once). Measured 2026-12-13 at 1280px and device pixel ratio 2
 * on the dev build: 1.9ms median and 6.8ms p95 of script per frame across the run, which lasts 4.2s and then stops.
 * Device pixels are capped at 2 (1 on a low-end device). The loop pauses while the tab is hidden or the portrait is
 * scrolled away and resumes where it stopped.
 *
 * The photograph is the content: it is in the page as an `<img>` with its alt text from the server's first paint, and
 * the canvas is decorative (`aria-hidden`). Still path (reduced motion or the Globe motion setting), no 2D context or
 * an image that fails to load: no canvas, the photograph as it is.
 */
import { useEffect, useRef, useState } from 'react';
import { isLowEndCapability } from '@/lib/low-end';
import { clamp01 } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import { useStill } from '../motion/prefers';

const ASSEMBLE_MS = 2600;
const DEVELOP_MS = 800; // the photograph fades in under the dots
const DISSOLVE_MS = 800; // the dots fade out
const TOTAL_MS = ASSEMBLE_MS + DEVELOP_MS + DISSOLVE_MS;

const easeOut = (t: number) => 1 - (1 - t) ** 3;
const easeInOut = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);

type Field = {
  n: number;
  /** settled position, in units of the portrait's width, centred */
  tx: Float32Array;
  ty: Float32Array;
  /** relief: darker cells sit further back while the portrait turns */
  tz: Float32Array;
  /** where each dot starts, on a loose shell */
  sx: Float32Array;
  sy: Float32Array;
  sz: Float32Array;
  /** radius as a fraction of a cell */
  r: Float32Array;
  /** 0..1, how late each dot leaves the cloud: the centre first, the edges last */
  delay: Float32Array;
  aspect: number;
  cols: number;
};

function sample(img: HTMLImageElement, cols: number): Field | null {
  const aspect = img.naturalHeight / img.naturalWidth;
  const rows = Math.round(cols * aspect);
  const c = document.createElement('canvas');
  c.width = cols;
  c.height = rows;
  const g = c.getContext('2d', { willReadFrequently: true });
  if (!g) return null;
  g.drawImage(img, 0, 0, cols, rows);
  const px = g.getImageData(0, 0, cols, rows).data;
  const keep: number[] = [];
  const dark: number[] = [];
  for (let y = 0; y < rows; y++) {
    for (let x = 0; x < cols; x++) {
      const i = (y * cols + x) * 4;
      const lum = (0.2126 * px[i]! + 0.7152 * px[i + 1]! + 0.0722 * px[i + 2]!) / 255;
      const d = 1 - lum;
      if (d < 0.1) continue; // a highlight: paper shows through
      keep.push(y * cols + x);
      dark.push(d);
    }
  }
  const n = keep.length;
  const f: Field = {
    n,
    tx: new Float32Array(n),
    ty: new Float32Array(n),
    tz: new Float32Array(n),
    sx: new Float32Array(n),
    sy: new Float32Array(n),
    sz: new Float32Array(n),
    r: new Float32Array(n),
    delay: new Float32Array(n),
    aspect,
    cols,
  };
  const rand = mulberry32(1955);
  const maxR = Math.hypot(0.5, aspect / 2);
  for (let k = 0; k < n; k++) {
    const cell = keep[k]!;
    const x = ((cell % cols) + 0.5) / cols - 0.5;
    const y = (Math.floor(cell / cols) + 0.5) / cols - aspect / 2;
    f.tx[k] = x;
    f.ty[k] = y;
    f.tz[k] = (dark[k]! - 0.5) * 0.28;
    f.r[k] = 0.5 * Math.sqrt(dark[k]!) * 1.08;
    // a loose shell around the portrait, like a cloud of cells before they wire up
    const u = rand() * 2 - 1;
    const th = rand() * Math.PI * 2;
    const rad = 0.75 + rand() * 0.6;
    const s = Math.sqrt(1 - u * u);
    f.sx[k] = rad * s * Math.cos(th);
    f.sy[k] = rad * u * 0.9;
    f.sz[k] = rad * s * Math.sin(th);
    f.delay[k] = Math.min(1, Math.hypot(x, y) / maxR) * 0.55 + rand() * 0.15;
  }
  return f;
}

export function NeuronPortrait({ src, onDeveloped }: { src: string; onDeveloped: () => void }) {
  const still = useStill();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [done, setDone] = useState(false);
  const developed = useRef(onDeveloped);
  developed.current = onDeveloped;

  useEffect(() => {
    const el = canvas.current;
    if (still || !el) {
      developed.current();
      return;
    }
    const ctx = el.getContext('2d', { alpha: true, desynchronized: true });
    if (!ctx) {
      developed.current();
      setDone(true);
      return;
    }
    const low = isLowEndCapability();
    const dprCap = low ? 1 : 2;
    let field: Field | null = null;
    let raf = 0;
    let elapsed = 0; // time spent running, so a pause resumes where it stopped
    let last = 0;
    let visible = true;
    let cssW = 0;
    let cssH = 0;
    let dpr = 1;
    let alive = true;
    let toldDeveloped = false;

    const resize = () => {
      const box = el.getBoundingClientRect();
      cssW = box.width;
      cssH = box.height;
      dpr = Math.min(window.devicePixelRatio || 1, dprCap);
      const w = Math.max(1, Math.round(cssW * dpr));
      const h = Math.max(1, Math.round(cssH * dpr));
      if (el.width !== w || el.height !== h) {
        el.width = w;
        el.height = h;
      }
    };

    const draw = (t: number) => {
      if (!field) return;
      const f = field;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, cssW, cssH);
      // the portrait covers the box as the <img> does (object-fit: cover, centred)
      const scale = Math.max(cssW, cssH / f.aspect);
      const cx = cssW / 2;
      const cy = cssH / 2;
      const cell = scale / f.cols;
      const a = clamp01(t / ASSEMBLE_MS);
      // it turns to face the reader as it gathers, and its relief flattens to the print's plane at the end
      const yaw = (1 - easeOut(a)) * 1.1;
      const pitch = (1 - easeOut(a)) * -0.35;
      const relief = Math.sin(Math.PI * a) * 1.0;
      const cyw = Math.cos(yaw);
      const syw = Math.sin(yaw);
      const cp = Math.cos(pitch);
      const sp = Math.sin(pitch);
      const persp = 2.4;
      const fade = 1 - clamp01((t - ASSEMBLE_MS - DEVELOP_MS) / DISSOLVE_MS);
      ctx.globalAlpha = fade;
      ctx.fillStyle = '#050505';
      ctx.beginPath();
      for (let k = 0; k < f.n; k++) {
        const p = easeInOut(clamp01((a - f.delay[k]! * 0.6) / 0.4));
        const x0 = f.sx[k]! + (f.tx[k]! - f.sx[k]!) * p;
        const y0 = f.sy[k]! + (f.ty[k]! - f.sy[k]!) * p;
        const z0 = f.sz[k]! + (f.tz[k]! * relief - f.sz[k]!) * p;
        // yaw about the vertical axis, then pitch about the horizontal one
        const x1 = x0 * cyw + z0 * syw;
        const z1 = -x0 * syw + z0 * cyw;
        const y1 = y0 * cp - z1 * sp;
        const z2 = y0 * sp + z1 * cp;
        const k3 = persp / (persp + z2);
        const r = f.r[k]! * cell * k3 * (0.55 + 0.45 * p);
        if (r < 0.35) continue;
        const px = cx + x1 * scale * k3;
        const py = cy + y1 * scale * k3;
        ctx.moveTo(px + r, py);
        ctx.arc(px, py, r, 0, 6.2832);
      }
      ctx.fill();
      ctx.globalAlpha = 1;
    };

    const frame = (now: number) => {
      raf = 0;
      if (!alive || !visible) return;
      elapsed += Math.min(64, now - (last || now));
      last = now;
      if (!toldDeveloped && elapsed >= ASSEMBLE_MS) {
        toldDeveloped = true;
        developed.current();
      }
      draw(elapsed);
      if (elapsed >= TOTAL_MS) {
        setDone(true);
        return;
      }
      raf = requestAnimationFrame(frame);
    };
    const start = () => {
      if (!raf && alive && visible && field && elapsed < TOTAL_MS) {
        last = 0;
        raf = requestAnimationFrame(frame);
      }
    };
    const stop = () => {
      if (raf) cancelAnimationFrame(raf);
      raf = 0;
    };

    const ro = new ResizeObserver(() => {
      resize();
      if (!raf) draw(elapsed);
    });
    ro.observe(el);
    const io = new IntersectionObserver(([e]) => {
      visible = Boolean(e?.isIntersecting) && document.visibilityState === 'visible';
      if (visible) start();
      else stop();
    });
    io.observe(el);
    const onVis = () => {
      visible = document.visibilityState === 'visible';
      if (visible) start();
      else stop();
    };
    document.addEventListener('visibilitychange', onVis);

    const img = new Image();
    img.decoding = 'async';
    img.src = src;
    img
      .decode()
      .then(() => {
        if (!alive) return;
        field = sample(img, low ? 48 : 72);
        if (!field) {
          developed.current();
          setDone(true);
          return;
        }
        resize();
        start();
      })
      .catch(() => {
        developed.current();
        setDone(true);
      });

    return () => {
      alive = false;
      stop();
      ro.disconnect();
      io.disconnect();
      document.removeEventListener('visibilitychange', onVis);
    };
  }, [src, still]);

  if (still || done) return null;
  return <canvas ref={canvas} className="kn-neurons" aria-hidden="true" />;
}
