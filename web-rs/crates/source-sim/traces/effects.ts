/**
 * Records the TypeScript `GameWorld` running a made map of effects, props, sounds and what else only the renderer
 * heeds, for `tests/effects_traces.rs`: every record and event of every tick. Run with
 * `web-rs/crates/source-sim/traces/run.sh effects`; `RUNS=60` records more, `DEBUG=seed,tick` prints a tick.
 */
import { BspEntity } from '../../../../lib/tf2-game/formats/keyvalues';
import { WorldCapture } from '../../../../lib/tf2-game/net/snapshot';
import { boxBrush, BoxWorld } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import { registerAllSimModules } from '../../../../lib/tf2-game/sim/register-all';
import { GameWorld } from '../../../../lib/tf2-game/sim/world';
import { hashNumbers, hashString, rng, writeFixture } from './record';

registerAllSimModules();
const debug = (process.env.DEBUG ?? '').split(',').map(Number);

const FX = [
  'info_particle_system',
  'env_sprite',
  'env_glow',
  'env_lightglow',
  'point_spotlight',
  'env_spark',
  'env_smokestack',
  'env_steam',
];
const PROPS = [
  'prop_dynamic',
  'prop_dynamic_override',
  'prop_dynamic_ornament',
  'prop_physics',
  'prop_physics_multiplayer',
  'prop_physics_override',
];
const INERT = [
  'env_tonemap_controller',
  'env_soundscape',
  'env_soundscape_proxy',
  'env_soundscape_triggerable',
  'env_sun',
  'color_correction',
  'shadow_control',
  'sky_camera',
  'water_lod_control',
  'light',
  'light_spot',
  'light_environment',
  'light_dynamic',
  'keyframe_rope',
  'move_rope',
  'infodecal',
  'info_overlay',
  'point_devshot_camera',
  'game_intro_viewpoint',
  'info_intermission',
  'info_player_start',
  'info_landmark',
  'path_corner',
  'phys_constraint',
  'phys_ballsocket',
  'phys_hinge',
  'env_wind',
  'env_cubemap',
  'func_ladder',
  'env_detail_controller',
];
const CLASSES = [
  'ambient_generic',
  'ambient_generic',
  ...FX,
  ...PROPS,
  'env_shake',
  'env_fade',
  'info_observer_point',
  'env_fog_controller',
  'info_null',
];
/** The inputs of all of them, and some that every entity has. */
const ANY = [
  'Enable',
  'Disable',
  'TurnOn',
  'TurnOff',
  'Toggle',
  'SetParent',
  'ClearParent',
  'Skin',
  'Alpha',
  'Color',
  'FireUser1',
  'AddOutput',
  'Nonsense',
  'Volume',
  'SetScale',
  'Start',
];
const INPUTS: Record<string, string[]> = {
  ambient_generic: ['PlaySound', 'StopSound', 'ToggleSound', 'Volume', 'Pitch', 'FadeIn', 'FadeOut'],
  env_shake: ['StartShake', 'StopShake', 'Amplitude', 'Frequency'],
  env_fade: ['Fade'],
  info_observer_point: ['Enable', 'Disable', 'SetParentAttachment', 'SetParentAttachmentMaintainOffset'],
  env_fog_controller: [
    'TurnOn',
    'TurnOff',
    'SetStartDist',
    'SetEndDist',
    'SetMaxDensity',
    'SetColor',
    'SetColorSecondary',
    'SetFarZ',
  ],
};
for (const c of FX)
  INPUTS[c] = [
    'Start',
    'Stop',
    'ShowSprite',
    'HideSprite',
    'ToggleSprite',
    'LightOn',
    'LightOff',
    'StartSpark',
    'StopSpark',
    'ToggleSpark',
    'SparkOnce',
    'DestroyImmediately',
    'SetScale',
  ];
for (const c of PROPS)
  INPUTS[c] = [
    'SetAnimation',
    'SetDefaultAnimation',
    'SetPlaybackRate',
    'TurnOn',
    'TurnOff',
    'Enable',
    'Disable',
    'EnableCollision',
    'DisableCollision',
    'SetBodyGroup',
    'EnableMotion',
    'DisableMotion',
    'Wake',
    'Sleep',
    'SetAnimationNoReset',
  ];

function valueHash(v: unknown): number {
  if (typeof v === 'boolean') return hashNumbers([1, +v]);
  if (typeof v === 'number') return hashNumbers([2, v]);
  if (typeof v === 'string') return hashNumbers([3, hashString(v)]);
  if (Array.isArray(v)) return hashNumbers([5, v.length, ...v.map(valueHash)]);
  const o = v as Record<string, unknown>;
  if (Object.keys(o).length === 3 && typeof o.x === 'number')
    return hashNumbers([4, o.x, o.y as number, o.z as number]);
  const keys = Object.keys(o).filter((k) => o[k] !== undefined);
  return hashNumbers([6, ...keys.sort().flatMap((k) => [hashString(k), valueHash(o[k])])]);
}

function run(seed: number) {
  const r = rng(seed * 6151 + 3);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const value = () =>
    pick([
      '',
      '0',
      '1',
      '3',
      '7',
      '-4',
      '0.5',
      '15',
      '300',
      '255 128 0',
      '10 20',
      ' 300 -1 x ',
      'open',
      'e3',
      'OnUser1 e2:Toggle::0:1',
    ]);
  const entities: [string, string][][] = [[['classname', 'worldspawn']]];
  const kinds: string[] = [];
  const n = 60;
  for (let i = 0; i < n; i++) {
    const cls = i < CLASSES.length ? CLASSES[i]! : r() < 0.35 ? pick(INERT) : pick(CLASSES);
    kinds.push(cls);
    const p: [string, string][] = [['classname', r() < 0.05 ? cls.toUpperCase() : cls]];
    const maybe = (chance: number, key: string, of: readonly string[]) => {
      if (r() < chance) p.push([key, pick(of)]);
    };
    if (r() < 0.8) p.push(['targetname', `e${i}`]);
    p.push(['origin', `${int(-400, 400)} ${int(-400, 400)} ${int(0, 200)}`]);
    maybe(0.4, 'angles', ['0 90 0', '10 -45 5']);
    maybe(0.5, 'spawnflags', ['0', '1', '2', '4', '16', '17', '32', '48', '64']);
    maybe(0.2, 'parentname', ['e1', 'e9', 'nobody']);
    maybe(0.3, 'StartDisabled', ['0', '1']);
    maybe(0.2, 'rendercolor', ['255 0 0', '10 200 30']);
    maybe(0.2, 'renderamt', ['0', '120']);
    if (cls === 'ambient_generic') {
      maybe(0.9, 'message', ['Ambient.Wind', 'ambient/water.wav', 'Ambient/Bird.MP3', 'a.ogg']);
      maybe(0.7, 'health', ['10', '5', '0', '20', '-1']);
      maybe(0.5, 'pitch', ['100', '80', '255']);
      maybe(0.7, 'radius', ['1250', '36', '0', '360', '4000', '-5']);
      maybe(0.4, 'SourceEntityName', ['e3', 'e8', 'nobody']);
    }
    if (PROPS.includes(cls)) {
      maybe(0.9, 'model', ['models/a.mdl', 'models/b.mdl']);
      maybe(0.5, 'DefaultAnim', ['', 'idle2']);
      maybe(0.5, 'solid', ['0', '6']);
      maybe(0.3, 'skin', ['1', '2']);
      maybe(0.3, 'body', ['1']);
      maybe(0.3, 'SetBodyGroup', ['2']);
      maybe(0.3, 'modelscale', ['1.5', '0.5']);
      p.push(['OnAnimationBegun', `e${int(0, n - 1)},Toggle,,0.1,-1`]);
      p.push(['OnBreak', `e${int(0, n - 1)},Disable,,0,-1`]);
    }
    if (FX.includes(cls)) {
      maybe(0.7, 'effect_name', ['smoke', 'fire']);
      maybe(0.7, 'start_active', ['0', '1']);
      if (cls === 'env_sprite' || cls === 'env_glow') maybe(0.9, 'model', ['sprites/glow.vmt']);
      for (const key of [
        'scale',
        'framerate',
        'VerticalGlowSize',
        'HorizontalGlowSize',
        'MinDist',
        'MaxDist',
        'spotlightlength',
        'spotlightwidth',
        'MaxDelay',
        'Magnitude',
        'TrailLength',
      ])
        maybe(0.3, key, ['0', '2.5', '40', 'x']);
    }
    if (cls === 'env_shake' || cls === 'env_fade')
      for (const key of ['amplitude', 'frequency', 'duration', 'radius', 'holdtime'])
        maybe(0.5, key, ['0', '3', '8.5']);
    if (cls === 'info_observer_point')
      for (const key of ['fov', 'defaultwelcome', 'match_summary']) maybe(0.5, key, ['0', '1', '75']);
    if (cls === 'env_fog_controller')
      for (const [key, of] of [
        ['fogenable', ['0', '1']],
        ['fogstart', ['500']],
        ['fogend', ['4000.5']],
        ['fogmaxdensity', ['0.6']],
        ['fogcolor', ['255 200 30', '1 2']],
        ['fogcolor2', ['300 -1 9']],
        ['farz', ['9000']],
      ] as const)
        maybe(0.6, key, of);
    entities.push(p);
  }
  for (const [team, x] of [
    ['2', -300],
    ['3', 300],
  ] as const)
    entities.push([
      ['classname', 'info_player_teamspawn'],
      ['origin', `${x} 0 8`],
      ['TeamNum', team],
    ]);

  const world = new GameWorld({
    map: {
      collision: new BoxWorld([boxBrush({ x: -512, y: -512, z: -64 }, { x: 512, y: 512, z: 0 })]),
      entities: entities.map((kv) => new BspEntity(kv)),
    } as never,
    options: { seed: seed * 131, rules: { preroundTime: 1, instantRespawn: true } },
  });
  const player = world.addPlayer('p');
  player.requestTeam(2);
  player.requestClass(3);
  const capture = new WorldCapture(null);
  const pokes: unknown[] = [];
  const hashes: number[] = [];
  for (let t = 0; t < 400; t++) {
    while (r() < 0.45) {
      const i = int(0, n - 1);
      const own = INPUTS[kinds[i]!];
      const input = r() < 0.004 ? 'Kill' : r() < 0.02 ? 'Break' : own && r() < 0.8 ? pick(own) : pick(ANY);
      const v = value();
      const by = r() < 0.5;
      pokes.push([t, `e${i}`, input, v, +by]);
      world.io.addEvent(`e${i}`, input, v, 0, by ? player : null, null);
    }
    world.step();
    const state: [string, number][] = world
      .drainEvents()
      .map((e, k) => [
        `event${k}.${e.type}`,
        valueHash(e.type === 'sound' ? { ...e, entity: e.entity || undefined } : e),
      ]);
    for (const c of capture.capture(world, t).list) {
      if (c.schema.id === 5 || c.schema.id === 6) continue; // the player's own, compared elsewhere
      state.push([
        `${c.key}.${c.schema.type}`,
        hashNumbers([
          c.key,
          c.serial,
          c.schema.id,
          +c.always,
          ...c.pub.map((v) => (typeof v === 'string' ? hashString(v) : Number(v))),
        ]),
      ]);
    }
    if (debug[0] === seed && debug[1] === t) console.error(JSON.stringify(state));
    hashes.push(hashNumbers(state.map((s) => s[1])));
  }
  return { seed: seed * 131, entities, pokes, hashes };
}

writeFixture(process.argv[2]!, { runs: Array.from({ length: Number(process.env.RUNS ?? 4) }, (_, i) => run(i + 1)) });
