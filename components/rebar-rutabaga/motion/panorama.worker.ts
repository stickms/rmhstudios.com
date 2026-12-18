/**
 * The lit hall, drawn off the main thread (Panorama.tsx).
 *
 * On the page's own thread every frame of the panorama was a main-thread frame, and in one of those the browser restyles
 * every running animation on the page: on the front page that was 150 to 250 ms a second for the 20 s the hall moves
 * after load or input. Here the worker owns the canvas, fetches and decodes the picture, uploads it, and runs the same
 * drift, drag and candle with its own frame clock. The page only forwards input as deltas.
 */
import {
  ACTIVE_MS,
  CANDLE_REST,
  DRIFT_RAD_PER_S,
  PITCH_LIMIT,
  START_PITCH,
  START_YAW,
  makeHall,
  type FromHall,
  type Hall,
  type ToHall,
} from './panorama-gl';

const scope = self as unknown as {
  postMessage(m: FromHall): void;
  onmessage: ((e: MessageEvent<ToHall>) => void) | null;
  requestAnimationFrame?: (cb: (now: number) => void) => number;
};

let canvas: OffscreenCanvas | null = null;
let gl: WebGL2RenderingContext | null = null;
let hall: Hall | null = null;
let ready = false;
let dead = false;
let on = true;
let yaw = START_YAW;
let pitch = START_PITCH;
let candle: [number, number] = [...CANDLE_REST];
let touched = false;
let activeUntil = performance.now() + ACTIVE_MS;
let pending = false;
let last = 0;
const t0 = performance.now();

const nextFrame = (cb: (now: number) => void) =>
  scope.requestAnimationFrame ? scope.requestAnimationFrame(cb) : (setTimeout(() => cb(performance.now()), 16) as unknown as number);

function draw(now: number) {
  if (!ready || dead || !hall || !canvas) return;
  hall.draw(canvas.width, canvas.height, yaw, pitch, candle, (now - t0) / 1000);
}

function frame(now: number) {
  pending = false;
  if (!ready || dead || !on) {
    last = 0;
    return;
  }
  const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
  last = now;
  if (!touched) yaw += DRIFT_RAD_PER_S * dt;
  draw(now);
  if (now < activeUntil) schedule();
  else last = 0;
}

function schedule() {
  if (pending || !ready || dead || !on) return;
  pending = true;
  nextFrame(frame);
}

function wake() {
  activeUntil = performance.now() + ACTIVE_MS;
  schedule();
}

async function upload(src: string) {
  const res = await fetch(src);
  if (!res.ok) throw new Error(String(res.status));
  const bmp = await createImageBitmap(await res.blob(), { premultiplyAlpha: 'none', imageOrientation: 'none' });
  try {
    if (dead || !gl || !hall) return;
    gl.bindTexture(gl.TEXTURE_2D, hall.tex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, bmp.width, bmp.height);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, bmp.width, bmp.height, gl.RGBA, gl.UNSIGNED_BYTE, bmp);
  } finally {
    bmp.close();
  }
}

scope.onmessage = (e) => {
  const m = e.data;
  switch (m.type) {
    case 'init': {
      canvas = m.canvas;
      canvas.width = m.w;
      canvas.height = m.h;
      canvas.addEventListener('webglcontextlost', (ev) => {
        ev.preventDefault();
        dead = true;
        scope.postMessage({ type: 'lost' });
      });
      gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'low-power' });
      hall = gl ? makeHall(gl) : null;
      if (!hall) {
        dead = true;
        scope.postMessage({ type: 'failed' });
        return;
      }
      upload(m.src)
        .then(() => {
          if (dead) return;
          ready = true;
          draw(performance.now());
          scope.postMessage({ type: 'ready' });
          wake();
        })
        .catch(() => {
          dead = true;
          scope.postMessage({ type: 'failed' });
        });
      return;
    }
    case 'size':
      if (!canvas) return;
      if (canvas.width !== m.w || canvas.height !== m.h) {
        canvas.width = m.w;
        canvas.height = m.h;
      }
      draw(performance.now());
      return;
    case 'look':
      if (m.reset) {
        yaw = START_YAW;
        pitch = START_PITCH;
      }
      yaw += m.dyaw;
      pitch = Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, pitch + m.dpitch));
      if (m.candle) candle = m.candle;
      if (m.touched) touched = true;
      wake();
      return;
    case 'wake':
      wake();
      return;
    case 'run':
      on = m.on;
      if (on) wake();
  }
};
