/** Effects made of every operator there is, played on a model that moves, and the cards they are drawn with. */
import {
  Bone,
  Box3,
  DstColorFactor,
  Group,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  OneFactor,
  PerspectiveCamera,
  PlaneGeometry,
  Quaternion,
  Vector3,
  type InstancedBufferAttribute,
  type Texture,
} from 'three';
import { createParticleEnvironment } from '@/lib/tf2-loadout/particles/attachments';
import { noise } from '@/lib/tf2-loadout/particles/operators';
import { ParticleRenderer } from '@/lib/tf2-loadout/particles/renderer';
import {
  ParticleSimulation,
  controlPoint,
  type ParticleEnvironment,
  type SimParticle,
} from '@/lib/tf2-loadout/particles/simulation';
import type {
  Params,
  ParticleBundle,
  ParticleDefinition,
  ParticleMaterial,
  ParticleOperator,
  ParticleTexture,
  ParticleValue,
} from '@/lib/tf2-loadout/particles/types';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, near, short, type Dice } from './base';

export const KEPT = 5;

type Make = (d: Dice) => Record<string, ParticleValue>;
const flag = (d: Dice) => (d.odds(0.3) ? d.odds(0.5) : d.upTo(2));
const three = (d: Dice, a: number, b: number) => [d.range(a, b), d.range(a, b), d.range(a, b)];
const point = (d: Dice) => d.upTo(5);
const exponent = (d: Dice) => d.pick([1, 1, 0.5, 2.5]);
const field = (d: Dice) => d.pick([1, 3, 4, 5, 7, 9, 10, 12, 13, 16, 2]);
const path: Make = (d) => ({
  'start control point number': point(d),
  'end control point number': point(d),
  bulge: d.range(-9, 9),
  'random bulge': 3,
});
const push: Make = (d) => ({
  speed_in_local_coordinate_system_min: three(d, -30, 0),
  speed_in_local_coordinate_system_max: three(d, 0, 60),
});
const cp: Make = (d) => ({ [d.pick(['control_point_number', 'control point number', 'control point'])]: point(d) });
const remap: Make = (d) => ({
  ...{
    'input minimum': d.range(-1, 1),
    'input maximum': d.range(0, 40),
    'output minimum': d.range(-2, 2),
    'output maximum': d.range(0, 9),
  },
  ...{
    'output field': field(d),
    'input field': d.pick([1, 3, 4, 5, 7, 8, 9, 10, 12, 13, 14, 16]),
    'output is scalar of initial random range': flag(d),
  },
  ...{
    'only active within specified input range': flag(d),
    'emitter lifetime start time (seconds)': d.range(-1, 1),
    'emitter lifetime end time (seconds)': d.range(-1, 3),
  },
  ...{ 'input control point number': point(d), 'input field 0-2 x/y/z': d.upTo(3), 'control point': point(d) },
  ...{
    'distance minimum': d.range(0, 9),
    'distance maximum': d.range(5, 80),
    'only active within specified distance': flag(d),
  },
  ...{
    'starting control point': point(d),
    'ending control point': point(d),
    'absolute value': flag(d),
    'invert absolute value': flag(d),
  },
  ...{
    'spatial noise coordinate scale': d.range(0, 1),
    'time noise coordinate scale': d.range(0, 3),
    'time coordinate offset': d.range(-3, 3),
  },
});
const remapVector: Make = (d) => ({
  ...remap(d),
  ...{
    'input minimum': three(d, -9, 0),
    'input maximum': three(d, 0, 40),
    'output minimum': three(d, 0, 1),
    'output maximum': three(d, 0, 2),
  },
  ...{ 'output field': d.pick([0, 2, 6, 3]), 'use local system': flag(d) },
});
const scalarToVector: Make = (d) => ({
  ...remapVector(d),
  'input minimum': d.range(-1, 1),
  'input maximum': d.range(0, 9),
});

const INITIALIZERS: Record<string, Make> = {
  'lifetime random': (d) => ({
    lifetime_min: d.range(0, 1),
    lifetime_max: d.range(0.2, 3),
    lifetime_random_exponent: exponent(d),
  }),
  'radius random': (d) => ({
    radius_min: d.range(0, 5),
    radius_max: d.range(0, 9),
    radius_random_exponent: exponent(d),
  }),
  'alpha random': (d) => ({
    alpha_min: d.range(0, 255),
    alpha_max: d.range(0, 255),
    alpha_random_exponent: exponent(d),
  }),
  'color random': (d) => ({
    ...{
      color1: [...three(d, 0, 255), 255],
      color2: three(d, 0, 255),
      tint_perc: d.range(0, 1),
      'tint control point': point(d),
    },
    ...{ 'tint clamp min': three(d, 0, 90), 'tint clamp max': three(d, 90, 255) },
  }),
  'rotation random': (d) => ({
    rotation_initial: d.range(-90, 90),
    rotation_offset_min: d.range(-90, 0),
    rotation_offset_max: d.range(0, 360),
    rotation_random_exponent: exponent(d),
  }),
  'rotation yaw random': (d) => ({
    yaw_initial: d.range(-90, 90),
    yaw_offset_min: d.range(-90, 0),
    yaw_offset_max: d.range(0, 360),
    yaw_random_exponent: exponent(d),
  }),
  'rotation yaw flip random': (d) => ({ 'flip percentage': d.pick([0.3, 40, 1]) }),
  'rotation speed random': (d) => ({
    ...{
      rotation_speed_constant: d.range(-90, 90),
      rotation_speed_random_min: d.range(-90, 0),
      rotation_speed_random_max: d.range(0, 90),
    },
    ...{ rotation_speed_random_exponent: exponent(d), randomly_flip_direction: flag(d) },
  }),
  'sequence random': (d) => ({ sequence_min: d.upTo(3), sequence_max: d.upTo(6) }),
  'trail length random': (d) => ({
    length_min: d.range(0, 1),
    length_max: d.range(0, 1),
    length_random_exponent: exponent(d),
  }),
  'position within sphere random': (d) => ({
    ...cp(d),
    ...push(d),
    ...{
      distance_min: d.range(0, 9),
      distance_max: d.range(0, 30),
      distance_bias: three(d, -1, 2),
      distance_bias_absolute_value: [d.pick([0, 1, -1]), d.pick([0, 1, -1]), 0],
    },
    ...{
      'bias in local system': flag(d),
      speed_min: d.range(0, 9),
      speed_max: d.range(0, 60),
      speed_random_exponent: exponent(d),
    },
  }),
  'position within box random': (d) => ({ ...cp(d), min: three(d, -20, 0), max: three(d, 0, 20) }),
  'position modify offset random': (d) => ({
    ...cp(d),
    'offset min': three(d, -9, 0),
    'offset max': three(d, 0, 9),
    'offset proportional to radius 0/1': flag(d),
    'offset in local space 0/1': flag(d),
  }),
  'position modify warp random': (d) => ({ ...cp(d), 'warp min': three(d, 0, 1), 'warp max': three(d, 1, 2) }),
  'velocity random': (d) => ({
    ...cp(d),
    ...push(d),
    random_speed_min: d.range(0, 9),
    random_speed_max: d.range(0, 50),
  }),
  'velocity noise': (d) => ({
    ...cp(d),
    ...{
      'output minimum': three(d, -30, 0),
      'output maximum': three(d, 0, 30),
      'spatial coordinate offset': three(d, -9, 9),
      'spatial noise coordinate scale': d.range(0, 1),
    },
    ...{
      'time coordinate offset': d.range(0, 9),
      'time noise coordinate scale': d.range(0, 2),
      'absolute value': [0, 1, 0],
      'invert abs value': [0, 1, 1],
    },
    ...{ 'apply velocity in local space (0/1)': flag(d) },
  }),
  'velocity inherit from control point': (d) => ({ ...cp(d), 'velocity scale': d.range(-1, 2) }),
  'position from parent particles': (d) => ({
    'random parent particle distribution': flag(d),
    'inherited velocity scale': d.range(0, 1),
  }),
  'position on model random': (d) => ({ ...cp(d), 'hitbox scale': d.range(0.5, 1.5) }),
  'position along path random': (d) => ({ ...path(d), 'maximum distance': d.range(0, 9) }),
  'position along path sequential': (d) => ({
    ...path(d),
    'maximum distance': d.range(0, 9),
    'particles to map from start to end': d.upTo(20),
    'restart behavior (0 = bounce, 1 = loop )': flag(d),
  }),
  'lifetime from sequence': (d) => ({ 'frames per second': d.range(1, 30) }),
  'remap scalar to vector': scalarToVector,
  'remap control point to scalar': remap,
  'remap control point to vector': remapVector,
  'remap initial scalar': remap,
  'remap initial distance to control point to scalar': remap,
  'remap noise to scalar': remap,
};
const strength: Make = (d) =>
  d.odds(0.3)
    ? {
        'operator start fadein': d.range(0, 0.5),
        'operator end fadein': d.range(0, 1),
        'operator start fadeout': d.range(0.5, 1),
        'operator end fadeout': d.range(0.5, 2),
        'operator fade oscillate': d.range(0, 1),
      }
    : {};
const fade =
  (way: string): Make =>
  (d) => ({
    ...{
      [`fade ${way} time min`]: d.range(0, 0.5),
      [`fade ${way} time max`]: d.range(0, 1),
      [`fade ${way} time exponent`]: exponent(d),
    },
    ...{
      'proportional 0/1': flag(d),
      'ease in and out': flag(d),
      'fade bias': d.range(0, 1),
      'fade in curve exponent': d.range(0, 3),
    },
  });
const spin =
  (prefix: string): Make =>
  (d) => ({
    [`${prefix}stop_time`]: d.range(0, 1),
    [`${prefix}rate_degrees`]: d.range(-360, 360),
    [`${prefix}rate_min`]: d.range(0, 90),
  });
const wave =
  (range: (d: Dice, a: number, b: number) => ParticleValue, fields: number[]): Make =>
  (d) => ({
    ...{ 'oscillation field': d.pick(fields), 'proportional 0/1': flag(d), 'start/end proportional': flag(d) },
    ...{
      'start time min': d.range(0, 0.2),
      'start time max': d.range(0, 0.5),
      'end time min': d.range(0.5, 1),
      'end time max': d.range(0.5, 2),
    },
    ...{
      'oscillation rate min': range(d, -5, 0),
      'oscillation rate max': range(d, 0, 9),
      'oscillation frequency min': range(d, 0, 1),
      'oscillation frequency max': range(d, 0, 5),
    },
    ...{ 'oscillation multiplier': d.range(0, 3), 'oscillation start phase': d.range(0, 1) },
  });
const places: Make = (d) => ({
  'control point to offset positions from': point(d),
  'set positions in world space': flag(d),
  ...Object.fromEntries(
    ['first', 'second', 'third', 'fourth'].flatMap((n) =>
      d.odds(0.6)
        ? [
            [`${n} control point number`, point(d)],
            [`${n} control point location`, three(d, -30, 30)],
          ]
        : [],
    ),
  ),
});
const OPERATORS: Record<string, Make> = {
  'movement basic': (d) => ({ gravity: three(d, -50, 50), drag: d.range(0, 0.3) }),
  'movement lock to control point': (d) => ({
    ...cp(d),
    ...{ start_fadeout_min: d.range(0, 0.5), start_fadeout_max: d.range(0, 1), start_fadeout_exponent: exponent(d) },
    ...{ end_fadeout_min: d.range(0.5, 1), end_fadeout_max: d.range(0.5, 2), 'lock rotation': flag(d) },
  }),
  'movement lock to bone': (d) => ({ 'lifetime fade start': d.range(0, 1), 'lifetime fade end': d.range(0.5, 2) }),
  'movement rotate particle around axis': (d) => ({
    'control point': point(d),
    'rotation axis': three(d, -1, 1),
    'rotation rate': d.range(-360, 360),
    'use local space': flag(d),
  }),
  'movement max velocity': (d) => ({ 'maximum velocity': d.range(0, 60) }),
  'movement dampen relative to control point': (d) => ({
    ...cp(d),
    'falloff range': d.range(1, 90),
    'dampen scale': d.range(0, 9),
  }),
  'movement match particle velocities': (d) => ({
    'direction matching strength': d.range(0, 9),
    'speed matching strength': d.range(0, 9),
  }),
  'radius scale': (d) => ({
    start_time: d.range(0, 0.5),
    end_time: d.range(0.3, 1),
    ease_in_and_out: flag(d),
    scale_bias: d.pick([0.5, 0.2, 0.9, 0, 1]),
    radius_start_scale: d.range(0, 2),
    radius_end_scale: d.range(0, 2),
  }),
  'color fade': (d) => ({
    fade_start_time: d.range(0, 0.5),
    fade_end_time: d.range(0.3, 1),
    ease_in_and_out: flag(d),
    color_fade: three(d, 0, 255),
  }),
  'alpha fade in random': fade('in'),
  'alpha fade out random': fade('out'),
  'alpha fade and decay': (d) => ({
    start_fade_in_time: d.range(0, 0.2),
    end_fade_in_time: d.range(0, 0.5),
    start_fade_out_time: d.range(0.3, 0.9),
    end_fade_out_time: d.range(0.8, 1.5),
    start_alpha: d.range(0, 1),
    end_alpha: d.range(0, 1),
  }),
  'lifespan decay': () => ({}),
  'rotation basic': () => ({}),
  'rotation spin roll': spin('spin_'),
  'rotation spin yaw': spin('yaw_'),
  'rotation orient to 2d direction': (d) => ({ 'rotation offset': d.range(-90, 90) }),
  'rotation orient relative to cp': (d) => ({ 'rotation offset': d.range(-90, 90), 'control point': point(d) }),
  'oscillate scalar': wave((d, a, b) => d.range(a, b), [3, 4, 7, 16, 10, 12, 5]),
  'oscillate vector': wave(three, [0, 6, 2]),
  'movement lock to saved position along path': path,
  'movement maintain position along path': path,
  'cull when crossing plane': (d) => ({
    'plane normal': three(d, -1, 1),
    'control point for point on plane': point(d),
    'cull plane offset': d.range(20, 90),
  }),
  'cull relative to model': (d) => ({ 'cull outside instead of inside': d.odds(0.2) }),
  'remap distance to control point to scalar': remap,
  'remap distance to control point to vector': remapVector,
  'remap distance between two control points to scalar': remap,
  'remap scalar': remap,
  'noise scalar': remap,
  'set child control points from particle positions': (d) => ({
    'first control point to set': d.upTo(3),
    '# of control points to set': d.upTo(4),
    'first particle to copy': d.upTo(2),
    'group id to affect': d.upTo(2),
    'set cp orientation for particles': flag(d),
  }),
  'set control point positions': places,
  'set control point to player': (d) => ({ 'control point number': point(d), 'control point offset': three(d, -9, 9) }),
  "set control point to particles' center": (d) => ({
    'control point number to set': point(d),
    'center offset': three(d, -9, 9),
  }),
  'remap cp speed to cp': (d) => ({
    'input control point': point(d),
    'input minimum': 0,
    'input maximum': d.range(1, 300),
    'output control point': point(d),
    'output field 0-2 x/y/z': d.upTo(3),
    'output minimum': 0,
    'output maximum': d.range(0, 50),
  }),
};
const FORCES: Record<string, Make> = {
  'random force': (d) => ({ 'min force': three(d, -90, 0), 'max force': three(d, 0, 90) }),
  'pull towards control point': (d) => ({
    ...cp(d),
    'amount of force': d.range(-90, 90),
    'falloff power': d.pick([0, 1, 2]),
  }),
  'twist around axis': (d) => ({
    'twist axis': three(d, -1, 1),
    'object local space axis 0/1': flag(d),
    'amount of force': d.range(-90, 90),
  }),
};
const CONSTRAINTS: Record<string, Make> = {
  'constrain distance to control point': (d) => ({
    ...cp(d),
    'offset of center': three(d, -9, 9),
    'minimum distance': d.range(0, 9),
    'maximum distance': d.range(5, 60),
  }),
  'constrain distance to path between two control points': (d) => ({
    ...path(d),
    'minimum distance': d.range(0, 9),
    'maximum distance': d.range(5, 60),
  }),
  'prevent passing through a plane': (d) => ({
    ...cp(d),
    'plane normal': three(d, -1, 1),
    'plane point': three(d, -30, 0),
    'global normal': flag(d),
    'global origin': flag(d),
  }),
  'collision via traces': (d) => ({
    'radius scale': d.range(0, 1),
    'brush only': flag(d),
    'kill particle on collision': d.odds(0.2),
    'amount of bounce': d.range(0, 1),
    'amount of slide': d.range(0, 1),
  }),
};
const steady: Make = (d) => ({
  emission_start_time: d.odds(0.5) ? 0 : d.range(0, 0.5),
  emission_duration: d.odds(0.6) ? 0 : d.range(0.1, 1),
  'use parent particles for emission scaling': d.odds(0.1),
});
const EMITTERS: Record<string, Make> = {
  emit_continuously: (d) => ({ ...steady(d), emission_rate: d.range(5, 60) }),
  emit_instantaneously: (d) => ({
    ...steady(d),
    num_to_emit: d.upTo(30),
    num_to_emit_minimum: d.pick([-1, 3]),
    'emission count scale control point': d.pick([-1, -1, 1]),
    'emission count scale control point field': d.upTo(3),
  }),
  'emit noise': (d) => ({
    ...steady(d),
    'emission minimum': d.range(0, 9),
    'emission maximum': d.range(9, 60),
    'absolute value': flag(d),
    'invert absolute value': flag(d),
    'time noise coordinate scale': d.range(0, 9),
  }),
};
const card: Make = (d) => ({
  ...{
    'animation rate': d.range(0, 9),
    'second sequence animation rate': d.range(0, 9),
    animation_fit_lifetime: flag(d),
    'use animation rate as fps': flag(d),
  },
  ...{ orientation_type: d.upTo(5), 'orientation control point': point(d), forward_angle: d.range(-90, 90) },
  ...{ 'min length': d.range(0, 5), 'max length': d.range(5, 90), 'length fade in time': d.range(0, 0.5) },
  ...{ subdivision_count: d.upTo(5), texel_size: d.range(0.2, 3), texture_scroll_rate: d.range(-3, 3) },
});
const RENDERERS: Record<string, Make> = {
  render_animated_sprites: card,
  render_sprite_trail: card,
  render_rope: card,
  render_screen_velocity_rotate: card,
};

/** Not all that an operator may be told, and some of it as the texts the files have. */
function said(d: Dice, make: Make): Params {
  const write = (v: ParticleValue): ParticleValue => {
    if (typeof v === 'boolean' || d.odds(0.9)) return v;
    return Array.isArray(v) ? d.pick([v.join(' '), `[${v.join(' ')}]`]) : String(v).replace(/^0\./, '.');
  };
  return Object.fromEntries(
    Object.entries(make(d))
      .filter(() => d.odds(0.75))
      .map(([k, v]) => [k, write(v)]),
  );
}
function some(d: Dice, from: Record<string, Make>, most: number, always?: string): ParticleOperator[] {
  const names = Array.from({ length: d.upTo(most + 1) }, () => (d.odds(0.02) ? 'mystery' : d.pick(Object.keys(from))));
  if (always && d.odds(0.8)) names.splice(d.upTo(names.length + 1), 0, always);
  return names.map((name) => ({
    function: name,
    params: { ...said(d, from[name] ?? (() => ({}))), ...said(d, strength) },
  }));
}

function definition(d: Dice, name: string, children: ParticleDefinition['children']): ParticleDefinition {
  return {
    name,
    options: said(d, () => ({
      ...{
        max_particles: 3 + d.upTo(40),
        initial_particles: d.odds(0.3) ? d.upTo(9) : 0,
        'group id': d.upTo(2),
        radius: d.range(1, 9),
        color: [...three(d, 0, 255), 200].slice(0, 3 + d.upTo(2)),
      },
      ...{
        rotation: d.range(0, 6),
        rotation_speed: d.range(-1, 1),
        sequence_number: d.upTo(4),
        'sequence_number 1': d.upTo(4),
        'sort particles': flag(d),
      },
    })),
    material: d.odds(0.9) ? d.pick(['card', 'plain']) : undefined,
    initializers: some(d, INITIALIZERS, 5, 'lifetime random'),
    operators: some(d, OPERATORS, 6, 'movement basic'),
    forces: some(d, FORCES, 1),
    constraints: some(d, CONSTRAINTS, 1),
    emitters: some(d, EMITTERS, 1, d.pick(['emit_continuously', 'emit_instantaneously'])),
    renderers: some(d, RENDERERS, 1, 'render_animated_sprites'),
    children,
  };
}

function material(d: Dice): ParticleMaterial {
  const uv = () => [0, 0, 0, 0].map(() => d.range(0, 1)) as [number, number, number, number];
  const texture = (): ParticleTexture => ({
    ...{
      width: d.pick([64, 128, 256]),
      height: d.pick([64, 256]),
      flags: d.upTo(512),
      frames: Array.from({ length: 1 + d.upTo(4) }, (_, i) => `f${i}`),
    },
    sequences: Object.fromEntries(
      [10, 2, 0]
        .filter(() => d.odds(0.6))
        .map((k) => {
          const frames = Array.from({ length: d.odds(0.05) ? 0 : 1 + d.upTo(4) }, () => ({
            duration: d.range(0.01, 1),
            uv: d.odds(0.5) ? [uv(), uv()] : [uv()],
          }));
          return [
            String(k),
            { clamp: d.odds(0.5), duration: d.odds(0.2) ? 0 : frames.reduce((sum, f) => sum + f.duration, 0), frames },
          ];
        }),
    ),
  });
  const number = (a: number, b: number) => String(Math.round(d.range(a, b) * 100) / 100).replace(/^0\./, '.');
  const params: Record<string, string> = {
    ...{
      $blendframes: d.pick(['0', '1']),
      $dualsequence: '1',
      $maxlumframeblend1: '1',
      $maxlumframeblend2: d.pick(['0', '1']),
      $extractgreenalpha: '1',
      $depthblend: d.pick(['0', '1']),
    },
    ...{
      $addself: number(0, 2),
      $addoverblend: '1',
      $additive: '1',
      $spriterendermode: d.pick(['5', '2']),
      $mod2x: '1',
      $ignorez: '1',
      $color: d.pick(['[1 .5 0.25]', '{255 128 0}', '1 2 3', '[1 2]', 'x']),
    },
    ...{
      $color2: '[.5 .5 1]',
      $overbrightfactor: number(0, 3),
      $overbright: number(0, 3),
      $addbasetexture2: number(0, 2),
      $detailblendfactor: number(0, 2),
      $alphatest: '1',
      $alphatestreference: number(0, 1),
    },
    ...{
      $depthblendscale: number(1, 90),
      $refractamount: number(0, 1),
      $sequence_blend_mode: d.pick(['0', '1', '2']),
      $zoomanimateseq2: number(0, 3),
      $minsize: number(0, 1),
      $maxsize: number(1, 3),
      $startfadesize: number(1, 2),
    },
    ...{
      $endfadesize: number(2, 3),
      $alpha: d.pick([number(0, 1), '', 'x']),
      $frame: number(0, 3),
      $maxdistance: number(50, 400),
      $farfadeinterval: number(10, 200),
      $junk: 'models/x',
    },
  };
  const word = () => d.pick(['1', '.5', '-2', '$alpha', '$out', '$Frame', '$junk', '$none', 'x', '', '90']);
  const keys: Record<string, string[]> = {
    ...{
      AnimatedTexture: ['animatedTextureFrameRate'],
      TextureScroll: ['textureScrollAngle', 'textureScrollRate'],
      Sine: ['sinePeriod', 'sineMin', 'sineMax', 'timeOffset'],
      LinearRamp: ['rate', 'initialValue'],
    },
    ...{
      Equals: ['srcVar1'],
      Add: ['srcVar1', 'srcVar2'],
      Subtract: ['srcVar1', 'srcVar2'],
      Multiply: ['srcVar1', 'srcVar2'],
      Clamp: ['min', 'max', 'srcVar1'],
      Mystery: ['a'],
    },
  };
  const proxies = Array.from({ length: d.upTo(5) }, () => {
    const key = d.pick(Object.keys(keys));
    if (d.odds(0.05)) return { key, value: 'word' };
    const args = keys[key]!.filter(() => d.odds(0.85)).map((name) => ({ key: name, value: word() }));
    if (d.odds(0.8)) args.push({ key: 'resultVar', value: d.pick(['$alpha', '$out', '$FRAME']) });
    return { key, value: [...args, ...(d.odds(0.1) ? [{ key: 'min', value: [{ key: 'a', value: 'b' }] }] : [])] };
  });
  const names = ['$basetexture', '$normalmap', '$texture2', '$basetexture2', '$detail', '$ramptexture'].filter((name) =>
    d.odds(name === '$basetexture' ? 0.8 : 0.2),
  );
  return {
    shader: d.pick(['spritecard', 'spritecard', 'unlitgeneric', 'refract']),
    params: Object.fromEntries(Object.entries(params).filter(() => d.odds(0.25))),
    proxies,
    textures: Object.fromEntries(names.map((name) => [name, texture()])),
  };
}

function bundle(d: Dice): ParticleBundle {
  const child = (system: string) => ({ system, delay: d.pick([0, 0, 0.3]) });
  const broken = d.odds(0.02);
  const all = [
    definition(
      d,
      'root',
      ['a', 'b', 'c', ...(broken ? [d.pick(['root', 'gone'])] : [])].filter(() => d.odds(broken ? 1 : 0.4)).map(child),
    ),
    definition(d, 'a', d.odds(0.5) ? [child('c')] : []),
    definition(d, 'b', []),
    definition(d, 'c', []),
  ];
  const schema: Record<string, string> = {};
  if (d.odds(0.6)) schema.attachment = d.pick(['Unusual', 'gone', 'hand']);
  if (d.odds(0.3)) schema.attach_to_rootbone = d.pick(['1', '0']);
  if (d.odds(0.4)) schema.control_point_1 = d.pick(['hand', 'unusual', 'gone']);
  if (d.odds(0.2)) schema.control_point_4 = 'HAND';
  if (d.odds(0.2)) schema.refire_time = d.pick(['0.25', '1', '', 'x']);
  return {
    v: 1,
    id: d.upTo(4000),
    system: 'root',
    schema,
    systems: Object.fromEntries(all.map((s) => [s.name, s])),
    materials: { card: material(d), plain: material(d) },
  };
}

const turn = (d: Dice) =>
  new Quaternion().fromArray(
    new Quaternion(d.range(-1, 1), d.range(-1, 1), d.range(-1, 1), d.range(-1, 1)).normalize().toArray().map(short),
  );
const at = (d: Dice, far: number) => new Vector3(d.range(-far, far), d.range(-far, far), d.range(-far, far));
const matrix = (d: Dice, far: number) => {
  const placed = new Matrix4().compose(at(d, far), turn(d), new Vector3(1, 1, 1).multiplyScalar(d.range(0.8, 1.2)));
  return placed.fromArray(placed.toArray().map(short));
};

/** What the converter notes in a model's file. */
function extras(d: Dice) {
  const attachment = () => ({
    bone: d.pick(['bip_head', 'bip_hand', 'gone']),
    bind: matrix(d, 0.3).toArray(),
    ...(d.odds(0.7) ? { pose: matrix(d, 0.1).toArray() } : {}),
  });
  return {
    particleAttachments: { unusual: attachment(), hand: attachment() },
    ...(d.odds(0.5) ? { particleRoot: attachment() } : {}),
    ...(d.odds(0.7)
      ? {
          particleHitboxes: Array.from({ length: d.upTo(4) }, () => ({
            bone: d.pick(['bip_head', 'bip_hand', 'gone']),
            bind: matrix(d, 0.3).toArray(),
            min: three(d, -0.4, 0),
            max: three(d, 0, 0.4),
          })),
        }
      : {}),
  };
}

const particle = (p: SimParticle) => [
  p.id,
  p.hitbox,
  ...[
    p.born,
    p.age,
    p.life,
    p.radius,
    p.alpha,
    p.alpha2,
    p.roll,
    p.yaw,
    p.rollSpeed,
    p.sequence,
    p.sequence2,
    p.trail,
    p.pathT,
  ].map(near),
  ...[p.position, p.previous, p.velocity, p.color].map((v) => v.toArray().map(near)),
];

/** What the game's renderer does to use one again (`lib/tf2-game/render/entities/effects.ts`). */
function reset(sim: ParticleSimulation) {
  for (const sys of sim.systems) {
    sys.pool.push(...sys.particles);
    sys.particles.length = 0;
    sys.time = -sys.delay;
    sys.started = false;
    sys.emitterState.fill(0);
    delete (sys as { emit?: unknown }).emit;
  }
  Object.assign(sim, { time: 0, accumulator: 0, remaining: 16000 });
}
const ended = (sim: ParticleSimulation) =>
  sim.systems.every((s) =>
    s.definition.emitters.every((e) => {
      const length = Number(e.params.emission_duration ?? 0);
      return (
        e.function === 'emit_instantaneously' ||
        (length > 0 && s.time > Number(e.params.emission_start_time ?? 0) + length)
      );
    }),
  );

type Shown = Texture & { key: string; picture: string };

function play(d: Dice): Case {
  const effect = bundle(d);
  const modelled = d.odds(0.5);
  const [owner, body] = [modelled && d.odds(0.8), modelled && d.odds(0.8)].map((is) => (is ? new Group() : undefined));
  const bones = [owner, body].flatMap((root, i) =>
    root
      ? ['Bip_Head', 'bip_hand']
          .filter(() => d.odds(0.6))
          .map((name) => ({ whose: i, bone: Object.assign(new Bone(), { name, matrixAutoUpdate: false }) }))
      : [],
  );
  for (const { whose, bone } of bones) [owner, body][whose]!.add(bone);
  const wall = new Mesh(new PlaneGeometry(3, 3), new MeshBasicMaterial());
  wall.matrixAutoUpdate = false;
  wall.matrix.copy(matrix(d, 0.2));
  for (const root of [owner, body]) {
    if (!root) continue;
    root.matrixAutoUpdate = false;
    root.userData = extras(d);
  }
  // One wall is enough to run into: the item's, or the player's when there is no item.
  const walled = (owner ?? body) && d.odds(0.5);
  if (walled) (owner ?? body)!.add(wall);
  const placement = { x: d.range(-1, 1), y: d.pick([0, 0.5]), z: 0, s: d.pick([1, 1.5]) };
  const fallback = new Box3(at(d, 1).subScalar(1), at(d, 1).addScalar(1));
  const pose = () => {
    const [own, worn] = [matrix(d, 1), matrix(d, 1)];
    const placed = bones.map(({ bone }) => bone.matrix.copy(matrix(d, 0.5)).toArray());
    owner?.matrix.copy(own);
    body?.matrix.copy(worn);
    for (const root of [owner, body]) root?.updateMatrixWorld(true);
    const bounds = owner ? new Box3().setFromObject(owner) : fallback;
    return {
      owner: owner ? own.toArray() : null,
      body: body ? worn.toArray() : null,
      bones: placed,
      bounds: bounds.isEmpty() ? null : [bounds.min.toArray(), bounds.max.toArray()],
    };
  };
  const models = {
    ...{ owner: owner ? JSON.stringify(owner.userData) : null, body: body ? JSON.stringify(body.userData) : null },
    ...{
      bones: bones.map(({ whose, bone }) => [whose, bone.name]),
      placement,
      wall: walled ? wall.matrix.toArray() : null,
      first: modelled ? pose() : null,
    },
  };
  const frames: unknown[] = [];
  const ask = { bundle: JSON.stringify(effect), scale: placement.s, models: modelled ? models : null, frames };

  let environment: ParticleEnvironment = { points: new Map([[0, controlPoint()]]), player: new Vector3() };
  let update = () => {};
  if (modelled) ({ environment, update } = createParticleEnvironment(effect, owner, body, fallback, placement));
  let sim: ParticleSimulation;
  try {
    sim = new ParticleSimulation(effect, environment);
  } catch (error) {
    return {
      ask,
      got: String((error as Error).message)
        .replace(/^Particle graph.*/, 'endless')
        .replace('Missing particle system: ', ''),
    };
  }
  const textures = {
    get(texture: ParticleTexture | undefined, frame = 0) {
      if (!texture) return undefined;
      const owned = Object.values(effect.materials).flatMap((m) => Object.entries(m.textures));
      const count = texture.frames.length;
      return {
        key: owned.find(([, had]) => had === texture)![0],
        picture: texture.frames[((Math.floor(frame) % count) + count) % count],
      } as Shown;
    },
    dispose() {},
  };
  const renderer = new ParticleRenderer(sim, textures);
  const camera = new PerspectiveCamera();
  const got: unknown[] = [
    [[...sim.unsupported], near(sim.steadyStateSeconds()), sim.systems.map((s) => s.definition.name)],
  ];
  got.push(
    renderer.layers.map(({ material: m, system, needsScene }) => {
      const u = m.uniforms;
      const on = (name: string) => !!(m.defines as Record<string, number>)[name];
      const key = (name: string) => (u[name]!.value as Partial<Shown>).key ?? null;
      const doubled = m.blendSrc === DstColorFactor;
      return [
        [
          sim.systems.indexOf(system),
          key('uMap'),
          key('uSecond'),
          key('uRamp'),
          needsScene,
          doubled,
          !doubled && m.blendDst === OneFactor,
          m.depthTest,
        ],
        [
          'BLEND_FRAMES',
          'DUAL_SEQUENCE',
          'MAX_LUM1',
          'MAX_LUM2',
          'EXTRACT_GREEN_ALPHA',
          'PREMULTIPLIED',
          'SOFT_PARTICLE',
          'REFRACT',
        ].map(on),
        (u.uColor!.value as Vector3).toArray().map(near),
        [
          'uOverbright',
          'uAddSelf',
          'uAddSecond',
          'uAlphaTest',
          'uDepthScale',
          'uRefract',
          'uBlendMode',
          'uZoomSecond',
        ].map((name) => near(u[name]!.value as number)),
        on('SIZE_LIMITS') ? (u.uSize!.value as { toArray(): number[] }).toArray().map(near) : null,
      ];
    }),
  );
  const [stopAt, resetAt] = [d.odds(0.1) ? d.upTo(12) : -1, d.odds(0.1) ? d.upTo(12) : -1];
  for (let frame = 0; frame < 12; frame++) {
    const dt = d.pick([1 / 60, 1 / 60, 0.004, 0.05, 0.1, 0.3]);
    const moved: unknown[] = [];
    let posed: unknown = null;
    if (modelled) {
      if (d.odds(0.5)) posed = pose();
      update();
    } else {
      for (const index of [0, 1, 2, 3].filter(() => d.odds(0.4))) {
        let own = environment.points.get(index);
        if (!own) environment.points.set(index, (own = controlPoint()));
        own.position.copy(at(d, 40));
        own.rotation.copy(turn(d));
        moved.push([index, own.position.toArray(), own.rotation.toArray()]);
      }
    }
    camera.position.copy(at(d, 3));
    camera.quaternion.copy(turn(d));
    frames.push({
      dt,
      moved,
      posed,
      eye: [camera.position.toArray(), camera.quaternion.toArray()],
      stop: frame === stopAt,
      reset: frame === resetAt,
    });
    if (frame === stopAt) for (const sys of sim.systems) (sys as unknown as { emit(): void }).emit = () => {};
    if (frame === resetAt) reset(sim);
    sim.advance(dt);
    renderer.update(camera, placement.s);
    got.push([
      sim.systems.map((s) => s.particles.map(particle)),
      ended(sim),
      renderer.group.position.toArray().map(near),
      renderer.layers.map(({ geometry, attrs, material: m }) => {
        const count = geometry.instanceCount;
        const parts = Object.values(attrs) as InstancedBufferAttribute[];
        const cards = Array.from({ length: count }, (_, card) =>
          parts.flatMap((a) => [...a.array.slice(card * a.itemSize, (card + 1) * a.itemSize)]),
        );
        // How far each is from the camera, in the order they are drawn. Of two that are as far the last bit says which is
        // first, and it is not the same on two machines, so the cards themselves are put in an order of their own.
        const far = cards.map(([x, y, z]) => near(camera.position.distanceTo(new Vector3(x, y, z))));
        // A piece of a rope between particles at one place has no height and is not seen, and its width is what a last bit
        // left of it, stretched.
        for (const card of cards) if (Math.hypot(card[6]!, card[7]!, card[8]!) < 1e-9) card.fill(0, 3, 6);
        const numbers = cards.map((card) => card.map(near).join()).sort();
        const scroll = (m.uniforms.uUvTransform!.value as { toArray(): number[] }).toArray().slice(2).map(near);
        return [
          far,
          numbers,
          (m.uniforms.uMap!.value as Partial<Shown>).picture ?? null,
          scroll,
          near(m.uniforms.uAlpha!.value as number),
        ];
      }),
    ]);
  }
  return { ask, got };
}

function one(i: number): Case {
  const d = dice(i * 7919 + 11);
  if (i % 20) return play(d);
  const places = Array.from({ length: 20 }, () => at(d, d.pick([1, 50, 1e6])).toArray());
  return { ask: { places }, got: places.map(([x, y, z]) => near(noise(x!, y, z))) };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) yield one(i);
}
