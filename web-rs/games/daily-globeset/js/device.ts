/**
 * What the Rust page asks of a device that can be held up: the gyroscope ("walk around it", `useDeviceAttitude`), the
 * camera room view (`GlobeSetRoom`) and the WebXR one (`GlobeSetXr`, `xr.ts`). A script of its own (`page.json`'s
 * `chunk`); `src/ui/device.rs` loads it and draws everything. Nothing here asks a permission before a press.
 */
import {
  IDENTITY,
  MOTION_CONSENT_EVENT,
  angleBetween,
  deviceQuaternion,
  motionCapableDevice,
  motionPermissionGateExists,
  nlerp,
  orbitRotation,
  readMotionConsent,
  requestMotionAccess,
  screenAngle,
  writeMotionConsent,
  type Quat,
} from '@/lib/device-attitude';
import { closeRoomCamera, openRoomCamera, roomModeSupported } from '@/lib/globeset/room';
import { arSupported } from '@/lib/globeset/xr';
import type { Room, RoomState } from './xr';

type Hooks = {
  __gsEmit: (event: string) => void;
  __gsRun: (name: string, data: string) => void;
};
const hooks = window as unknown as Hooks;
const say = (event: object) => hooks.__gsEmit(JSON.stringify(event));

/* ── The gyroscope, as `useDeviceAttitude` with its defaults ─────────────── */

const still = () => document.documentElement.dataset.jellyMotion === 'still';
const consent = () => (motionPermissionGateExists() ? readMotionConsent() === true : readMotionConsent() !== false);

let enabled = consent();
/** The watchdog heard nothing: not offered until a sample arrives. */
let silent = false;
let stop: (() => void) | null = null;

const motion = () =>
  say({
    Motion: { offered: motionCapableDevice() && !still() && !silent, enabled },
  });

function listen(): () => void {
  let neutral: Quat | null = null;
  let target: Quat = IDENTITY;
  let current: Quat = IDENTITY;
  let frame = 0;
  let live = false;
  let watchdog = 0;
  silent = false;
  const step = () => {
    frame = 0;
    current = nlerp(current, target, 0.18);
    const settled = angleBetween(current, target) < 0.0015;
    if (settled) current = target;
    say({ Tilt: current });
    if (!settled) frame = requestAnimationFrame(step);
  };
  const schedule = () => {
    if (!frame) frame = requestAnimationFrame(step);
  };
  const turned = ({ alpha, beta, gamma }: DeviceOrientationEvent) => {
    if (alpha === null || beta === null || gamma === null) return;
    const device = deviceQuaternion(alpha, beta, gamma, screenAngle());
    neutral ??= device;
    target = orbitRotation(device, neutral, 1.5);
    if (!live) {
      live = true;
      silent = false;
      motion();
    }
    schedule();
  };
  const recenter = () => {
    neutral = null;
    target = IDENTITY;
    schedule();
  };
  const arm = () => {
    clearTimeout(watchdog);
    if (live || document.visibilityState === 'hidden') return;
    watchdog = window.setTimeout(() => {
      if (live) return;
      silent = true;
      motion();
    }, 2500);
  };
  window.addEventListener('deviceorientation', turned, { passive: true });
  window.addEventListener('orientationchange', recenter, { passive: true });
  window.screen?.orientation?.addEventListener?.('change', recenter);
  document.addEventListener('visibilitychange', arm);
  arm();
  return () => {
    clearTimeout(watchdog);
    cancelAnimationFrame(frame);
    window.removeEventListener('deviceorientation', turned);
    window.removeEventListener('orientationchange', recenter);
    window.screen?.orientation?.removeEventListener?.('change', recenter);
    document.removeEventListener('visibilitychange', arm);
    say({ Tilt: null });
  };
}

/** Starts or stops the sensor to match `enabled`. */
function sense() {
  const want = enabled && motionCapableDevice() && !still();
  if (want && !stop) stop = listen();
  else if (!want && stop) {
    stop();
    stop = null;
  }
  motion();
}

async function turnOn() {
  // Straight from the press: Safari counts nothing that was awaited first.
  if (!(await requestMotionAccess())) return hooks.__gsEmit('"Denied"');
  writeMotionConsent(true);
}

window.addEventListener(MOTION_CONSENT_EVENT, (event) => {
  enabled = (event as CustomEvent<boolean>).detail !== false;
  sense();
});
new MutationObserver(sense).observe(document.documentElement, {
  attributeFilter: ['data-jelly-motion'],
});

/* ── The camera ──────────────────────────────────────────────────────────── */

let stream: MediaStream | null = null;
/** An answer to an older ask is let go, its camera with it. */
let asked = 0;

function close() {
  asked += 1;
  closeRoomCamera(stream);
  stream = null;
}

async function camera() {
  // The same press asks for the gyroscope; declining it only costs the tilt.
  if (!enabled && motionCapableDevice() && !still()) void turnOn();
  close();
  const mine = asked;
  const result = await openRoomCamera();
  if (mine !== asked) {
    if (result.ok) closeRoomCamera(result.stream);
    return;
  }
  if (!result.ok) return say({ Camera: result.reason });
  stream = result.stream;
  const video = document.querySelector<HTMLVideoElement>('#gs-camera');
  if (video) {
    video.muted = true;
    video.srcObject = stream;
    void video.play().catch(() => {});
  }
  say({ Camera: 'live' });
}

window.addEventListener('pagehide', () => {
  if (!stream) return;
  close();
  say({ Camera: 'closed' });
});

/* ── WebXR ───────────────────────────────────────────────────────────────── */

let session: XRSession | null = null;
let room: Room | null = null;
let state: RoomState | null = null;

async function enter() {
  const overlay = document.querySelector<HTMLElement>('#gs-xr');
  if (!overlay || session) return;
  try {
    // Asked for first: it must come within the press, and three.js is still on its way.
    const asking = navigator.xr!.requestSession('immersive-ar', {
      requiredFeatures: ['local-floor'],
      optionalFeatures: ['hit-test', 'dom-overlay'],
      domOverlay: { root: overlay },
    });
    const [got, xr] = await Promise.all([asking, import('./xr')]);
    session = got;
    got.addEventListener(
      'end',
      () => {
        room?.dispose();
        room = null;
        session = null;
        say({ Ar: 'ended' });
      },
      { once: true },
    );
    say({ Ar: 'running' });
    room = await xr.start(got, overlay, () => state, {
      placed: () => say({ Ar: 'placed' }),
      pick: (index) => say({ Pick: index }),
    });
  } catch {
    void session?.end().catch(() => {});
    say({ Ar: 'failed' });
  }
}

/* ── What the page asks ──────────────────────────────────────────────────── */

hooks.__gsRun = (name, data) => {
  if (name === 'gyro') {
    if (enabled) writeMotionConsent(false);
    else void turnOn();
  } else if (name === 'camera') void camera();
  else if (name === 'close') close();
  else if (name === 'ar') void enter();
  else if (name === 'ar-end') void session?.end().catch(() => {});
  else if (name === 'ar-state') state = JSON.parse(data) as RoomState;
};

sense();
void arSupported().then((ar) => say({ Can: { ar, room: !ar && roomModeSupported() } }));
