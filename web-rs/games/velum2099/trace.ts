/**
 * Drives of VELUM 2099 played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). The
 * city, the car, the police, the laser and the campaign are the page's own classes, with three.js building its meshes
 * and nothing drawing them. Each act is some frames with the same keys held; after it, what the engine holds is written
 * down. A drive is physics, so the Rust test compares numbers within a millionth and not by a hash.
 *
 * The draws of `Math.random` that decide something go into the act; those of three.js and of the city's colours do not.
 */
// V8's sines are swapped for Rust's before anything runs, so the lines are the same whatever ran in the process first.
import '../../../scripts/web-rs/sums';
import type { Trace } from '../../../scripts/web-rs/trace-lines';

// eslint-disable-next-line @typescript-eslint/no-explicit-any -- the game's classes are `@ts-nocheck`
type Loose = any;

const globals = globalThis as Loose;
let store = new Map<string, string>();
// Defined, not assigned: in a test run these names may be there already and refuse to be written to.
const define = (name: string, value: unknown) =>
  Object.defineProperty(globals, name, { configurable: true, writable: true, value });
define('localStorage', {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
});
const context2d = new Proxy({}, { get: () => () => {}, set: () => true });
/** As much of an element as the engine's classes and the story's panels ask for while they are made. */
const element = (): Loose => ({
  getContext: () => context2d,
  width: 0,
  height: 0,
  appendChild() {},
  querySelector: () => element(),
});
define('document', { createElement: element, body: element() });
globals.CustomEvent ??= class {
  constructor(
    public type: string,
    public init: Loose,
  ) {}
};
define('window', {
  addEventListener() {},
  removeEventListener() {},
  localStorage: globals.localStorage,
  dispatchEvent: (e: Loose) => {
    if (e.type === 'velum2099:delivered') globals.__velumEvents.push({ delivered: e.detail ?? e.init.detail });
    else if (e.type === 'velum2099:contract-failed') globals.__velumEvents.push('contractFailed');
  },
});
globals.__velumEvents = [];

const three = await import('three');
const { CyberpunkScene } = await import('@/components/velum2099/game/scene/CyberpunkScene');
const { Vehicle } = await import('@/components/velum2099/game/vehicle/Vehicle');
const { MissionManager } = await import('@/components/velum2099/game/gameplay/MissionManager');
const { Weapon } = await import('@/components/velum2099/game/gameplay/Weapon');
const { StoryManager } = await import('@/components/velum2099/game/story/StoryManager');
const { StorySave } = await import('@/components/velum2099/game/story/StorySave');
const { StoryHud } = await import('@/components/velum2099/game/story/StoryHud');
// The story's panels, as far as the engine sees them: its own class with what draws replaced, so that the same trace
// runs under plain Node and under the test runner. The constructor calls `_injectStyle` first.
Object.assign(StoryHud.prototype, {
  _injectStyle(this: Loose) {
    globals.__velumHud = this;
    this.modal = null;
  },
  showChoice(this: Loose, _title: string, options: unknown, pick: unknown) {
    this.modal = { kind: 'choice', options, pick };
  },
  showEnding(this: Loose, _ending: unknown, next: unknown) {
    this.modal = { kind: 'next', next };
  },
  showMissionComplete(this: Loose, _info: unknown, next: unknown) {
    this.modal = { kind: 'next', next };
  },
  showMissionFail(this: Loose, _info: unknown, again: unknown, next: unknown) {
    this.modal = { kind: 'fail', again, next };
  },
  closeModal(this: Loose) {
    this.modal = null;
  },
  clearDialogue() {},
  show() {},
  showTracker() {},
  tick() {},
  updateTracker() {},
  dispose() {},
  showDialogue(speaker: Loose, text: string) {
    globals.__velumEvents.push({ dialogue: [speaker.name, text] });
  },
});
const { STORY_MISSIONS } = await import('@/components/velum2099/game/story/StoryData');

const DECIDES = /\.(update|findRoadTarget|_offerDelivery|_spawnOnePolice|_spawnGateAhead|_updatePredictionZones) /;
const cosmetic = Math.random.bind(Math);

function mulberry(seed: number) {
  let s = seed | 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The city with nothing that needs a graphics card. */
function city() {
  const scene: Loose = Object.create(CyberpunkScene.prototype);
  const plane = () => new three.PlaneGeometry(1, 1);
  Object.assign(scene, {
    scene: new three.Scene(),
    chunks: new Map(),
    signs: [],
    trafficVehicles: [],
    textureManager: null,
    proceduralTextures: {
      getFacade: () => new three.Texture(),
      getRoad: () => new three.Texture(),
      getGround: () => new three.Texture(),
    },
    _texCache: new Map(),
    _geoCache: new Map(),
    _allEdgeMeshes: [],
    _buildingEdgesEnabled: false,
    _dashGeoNS: plane(),
    _dashGeoEW: plane(),
    _stripeGeoNS: plane(),
    _stripeGeoEW: plane(),
    _winGeo: plane(),
    _dashMat: new three.MeshBasicMaterial(),
    _stripeMat: new three.MeshBasicMaterial(),
    _trafficSize: new three.Vector3(1.8, 0.7, 3.5),
  });
  scene._updateChunks(0, 0);
  return scene;
}

/** `CyberpunkScene.update`, the part that moves the world. */
function moveWorld(scene: Loose, position: Loose, dt: number) {
  scene._updateChunks(position.x, position.z);
  for (const tv of scene.trafficVehicles) {
    const along = tv.dir === 'ns' ? 'z' : 'x';
    const origin = tv.dir === 'ns' ? tv.originZ : tv.originX;
    tv.mesh.position[along] += tv.speed * dt;
    if (tv.mesh.position[along] > origin + 60) tv.mesh.position[along] = origin - 60;
  }
}

/** Who asked for a draw, as a stack names them. Read from the frames themselves: mapping each through the source maps,
 *  as `stack` does by itself under a TypeScript loader, is most of a drive's time. */
function caller(): string {
  const { prepareStackTrace, stackTraceLimit } = Error;
  Error.stackTraceLimit = 3;
  Error.prepareStackTrace = (_error, frames) => String(frames[2]);
  const at: { stack?: string } = {};
  Error.captureStackTrace(at);
  const said = at.stack ?? '';
  Object.assign(Error, { prepareStackTrace, stackTraceLimit });
  return said;
}

export const trace: Trace = function* (seed) {
  const r = mulberry(seed * 7919 + 13);
  const play = mulberry(seed * 31 + 5);
  const upTo = (n: number) => Math.floor(r() * n);
  let rolls: number[] = [];
  Math.random = () => {
    if (!DECIDES.test(caller())) return cosmetic();
    const roll = play();
    rolls.push(roll);
    return roll;
  };
  Date.now = () => 0;
  store = new Map();

  // Every third drive is free; the others go through the missions, some with a save far along.
  const id =
    seed % 3 === 0
      ? null
      : STORY_MISSIONS[
          (seed - 1 - Math.floor(seed / 3)) % STORY_MISSIONS.length
        ]!.id;
  const save = new StorySave() as InstanceType<typeof StorySave> & { data: Loose };
  save.startNew(STORY_MISSIONS[0]!.id);
  if (seed % 2) {
    Object.assign(save.data, {
      velaIntegrity: upTo(101),
      neurodriveAlert: upTo(101),
      evidenceFragments: Array.from({ length: upTo(11) }, (_, i) => `ev_${i}`),
      choices: r() < 0.5 ? { forgaveVela: true } : r() < 0.5 ? { finalSell: true } : {},
    });
    save.data.factionRep.staticSaints = upTo(80) - 20;
    save.data.factionRep.morrowSyn = upTo(80) - 20;
  }
  const best = upTo(3) * 700;
  store.set('neurodrive_best_credits', String(best));
  yield [{ save: structuredClone(save.data), best }];

  globals.__velumEvents = [];
  const scene = city();
  const car: Loose = new Vehicle(scene.scene);
  const toast = (text: string, kind: string) => globals.__velumEvents.push({ toast: [text, kind] });
  const mission: Loose = new MissionManager(scene, car, { onToast: toast });
  const weapon: Loose = new Weapon(scene, car, mission, { onToast: toast });
  let story: Loose = null;
  let heard: Loose = {};

  const see = () => {
    const at = (p: Loose) => (p ? [p.x, p.z] : null);
    let near = 0;
    let sum = 0;
    for (const c of scene.getCollidables(car.position, 30)) {
      near++;
      sum += c.box.min.x + c.box.max.z + c.box.max.y;
    }
    let cones = 0;
    for (const [, chunk] of scene.chunks)
      for (const c of chunk.collidables) if (c.type === 'cone') cones += c.mesh.position.x + c.mesh.position.z;
    const c = story?.current;
    const events = globals.__velumEvents;
    globals.__velumEvents = [];
    return {
      car: [
        car.position.x,
        car.position.y,
        car.position.z,
        car.rotation.y,
        car.velocity,
        car.lateralVelocity,
        car.steerAngle,
        car._driftAngle,
        car._collisionCooldowns.size,
      ],
      chunks: scene.chunks.size,
      near,
      sum,
      cones,
      traffic: scene.trafficVehicles.map((tv: Loose) => at(tv.mesh.position)),
      mission: {
        credits: mission.credits,
        best: mission.best,
        combo: mission.combo,
        phase: mission.phase,
        heat: mission.heat,
        drug: mission.isDrug,
        target: at(mission.target),
        color: mission.targetColor,
        timeLeft: mission.timeLeft,
        bust: mission._bustTimer,
        escape: mission._escapeTimer,
        downed: mission.copsBusted,
        police: mission.police.map((p: Loose) => [
          p.mesh.position.x,
          p.mesh.position.y,
          p.mesh.position.z,
          p.rot,
          p.speed,
          p.hp,
        ]),
      },
      laser: {
        heat: weapon.heatGauge,
        over: weapon.overheated,
        bolts: weapon._bolts.filter((b: Loose) => b.alive).map((b: Loose) => at(b.mesh.position)),
      },
      story: story && {
        state: story.state,
        objective: story.objIndex,
        label: story._objectiveLabel(),
        cargo: story.cargoIntegrity,
        carrying: story.carrying,
        got: c?.got ?? null,
        held: c?.held ?? null,
        timer: c?.timer ?? null,
        race: c?.raceIdx ?? null,
        beacons: (c?.beacons ?? []).map((b: Loose) => (b.pos ? [b.pos.x, b.pos.z, !!b.done] : null)).filter(Boolean),
        zones: (c?.zones ?? []).length,
        ghost: c?.ghost ? [c.ghost.position.x, c.ghost.position.y, c.ghost.position.z] : null,
      },
      save: structuredClone(save.data),
      events,
      modal: globals.__velumHud?.modal?.kind ?? null,
    };
  };

  const stop = () => {
    story?.dispose();
    story = null;
    globals.__velumHud = null;
    mission.setStoryMode(false);
    mission.onEvent = null;
    mission.setContract(null);
    mission.suspend();
  };
  const start = (to: string | null) => {
    story?.dispose();
    story = null;
    globals.__velumHud = null;
    mission.setStoryMode(!!to);
    if (!to) mission.onEvent = null;
    mission.startSession();
    if (to) {
      story = new StoryManager(scene, car, mission, save, {
        gameHud: { toast },
        onExit: () => (heard.exit = true),
      });
      story.startMission(to);
    }
  };
  const step = (input: Loose, dt: number) => {
    Object.assign(car.keys, input.keys);
    Object.assign(car.mobileInput, input.touch);
    if (input.capture && story) story._capturePressed = true;
    car.groundY = scene.getGroundHeight(car.position.x, car.position.z);
    car.update(dt);
    const collidables = scene.getCollidables(car.position, 30);
    mission.getPoliceCollidables(collidables);
    const collisions = car.checkCollisions(collidables, dt);
    moveWorld(scene, car.position, dt);
    mission.reportCollisions(collisions);
    mission.update(dt);
    if (story) {
      story.reportCollisions(collisions);
      story.update(dt);
    }
    if (input.fire || input.touch.fire) weapon.fire();
    weapon.update(dt);
    if (story) story.getHudState();
    else mission.getState();
  };

  const act = (what: Loose) => {
    const taken = rolls;
    rolls = [];
    return [{ ...what, rolls: taken, see: see() }, {}] as [unknown, unknown];
  };

  heard = {};
  start(id);
  yield act({ start: id });

  for (let turn = 0; turn < 110; turn++) {
    if (heard.exit) {
      heard = {};
      stop();
      yield act({ stop: true });
      start(id);
      yield act({ start: id });
      continue;
    }
    const modal = globals.__velumHud?.modal;
    if (modal && r() < 0.6) {
      globals.__velumHud.modal = null;
      if (modal.kind === 'choice') {
        const pick = modal.options[upTo(modal.options.length)].id;
        modal.pick(pick);
        yield act({ choose: pick });
      } else {
        const again = modal.kind === 'fail' && r() < 0.8;
        (again ? modal.again : modal.next)();
        yield act({ proceed: again });
      }
      continue;
    }
    if (!story && r() < 0.03) {
      const spot = () => ({ x: (upTo(9) - 4) * 60, z: (upTo(9) - 4) * 60 });
      const contract = { pickup: spot(), drop: spot() };
      mission.setContract(contract);
      yield act({ contract });
      continue;
    }
    // Put near what is to be reached, so that the missions get to their ends.
    let warp: number[] | null = null;
    let face: number | null = null;
    const target = mission.target ?? story?.current?.beacons?.[0]?.pos;
    if (target && r() < 0.25) {
      warp = [target.x + (r() - 0.5) * 14, target.z + (r() - 0.5) * 14];
      car.position.x = warp[0];
      car.position.z = warp[1];
    } else if (mission.police.length && r() < 0.08) {
      // Face a cruiser, for the laser.
      const p = mission.police[0].mesh.position;
      warp = [p.x, p.z + 14];
      car.position.x = warp[0];
      car.position.z = warp[1];
      car.rotation.y = face = 0;
    }
    let steer = 0;
    if (mission.target) {
      const ry = car.rotation.y;
      const dx = mission.target.x - car.position.x;
      const dz = mission.target.z - car.position.z;
      const det = -Math.sin(ry) * dz - -Math.cos(ry) * dx;
      steer = det > 0 ? -1 : 1;
    }
    const wild = r() < 0.4;
    const left = wild ? r() < 0.3 : steer > 0;
    const right = wild ? r() < 0.3 : steer < 0;
    const input = {
      keys: {
        forward: r() < 0.8,
        backward: r() < 0.12,
        left,
        right,
        handbrake: r() < 0.15,
      },
      touch:
        r() < 0.2
          ? {
              active: true,
              steer: r() * 2.4 - 1.2,
              throttle: r(),
              brake: r() < 0.2 ? r() : 0,
              handbrake: r() < 0.2,
              fire: r() < 0.3,
            }
          : {
              active: false,
              steer: 0,
              throttle: 0,
              brake: 0,
              handbrake: false,
              fire: false,
            },
      fire: r() < (mission.police.length ? 0.8 : 0.15),
      capture: r() < 0.1,
    };
    const frames = 1 + upTo(r() < 0.15 ? 120 : 30);
    const dt = [0.05, 1 / 60, 0.033][upTo(3)]!;
    for (let i = 0; i < frames; i++) step(input, dt);
    yield act({ step: { input, dt, frames, warp, face } });
  }
};
