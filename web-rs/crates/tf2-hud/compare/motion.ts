/** The animations of a HUD: scripts read, and run through events and time. */
import { animEnvFor, panelProps } from '@/lib/tf2-hud/anim/base';
import { AnimController, type AnimValue } from '@/lib/tf2-hud/anim/controller';
import { manifestFiles, mergeScripts, parseAnimScript, type AnimScript } from '@/lib/tf2-hud/anim/parse';
import { animStyle, snapshotOf } from '@/lib/tf2-hud/anim/style';
import { propsFromMap } from '@/lib/tf2-hud/kv/props';
import { PAGES } from '@/lib/tf2-hud/pages';
import { COND_ENVS, type CondEnvName } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme, type Scheme } from '@/lib/tf2-hud/scheme/scheme';
import type { Case } from '../../../../scripts/web-rs/compare';
import { base, dice } from './base';

export const KEPT = 95;

const SCRIPT = 'scripts/hudanimations_tf.txt';
const MANIFEST = 'scripts/hudanimations_manifest.txt';
const BLOCKS = base(SCRIPT)!.split(/^(?=event\s)/im);
const GAME = parseAnimScript(base(SCRIPT)!);
const NAMES = [...GAME.events.keys()];
const LOOK = [
  ...panelProps(
    PAGES.flatMap((page) => page.files),
    base,
    COND_ENVS.windows,
    false,
  ).keys(),
];

type Dice = ReturnType<typeof dice>;

/** All the bits of a number, or nine decimals where a sine or a power may end in another bit. */
function exactly(n: number): string {
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, n + 0);
  return view.getBigUint64(0).toString(16);
}
const nearly = (n: number) => String(Math.round(n * 1e9));

function shown(v: AnimValue, num: (n: number) => string): unknown {
  if (typeof v === 'number') return num(v);
  if (typeof v === 'boolean') return v;
  return 'prefix' in v ? [v.prefix, num(v.value)] : [v.r, v.g, v.b, v.a];
}

/** A script that ends in the middle of a command has nothing for a name. Rust says "". */
function whole(script: AnimScript): AnimScript {
  for (const event of script.events.values())
    for (const c of event.commands) {
      if (c.t === 'run' || c.t === 'stop') c.event ??= '';
      else c.panel ??= '';
      if (c.t === 'stopAnimation') c.variable ??= '';
    }
  return script;
}

const listed = (script: AnimScript) =>
  [...script.events.values()].map((e) => [
    e.name,
    e.commands.map((c) => {
      const start = exactly(c.start);
      if (c.t === 'animate')
        return [
          start,
          c.t,
          c.panel,
          c.variable,
          c.target,
          c.interp.kind,
          exactly(c.interp.param ?? 0),
          exactly(c.duration),
        ];
      if (c.t === 'run' || c.t === 'stop') return [start, c.t, c.event];
      if (c.t === 'stopAnimation') return [start, c.t, c.panel, c.variable];
      return c.t === 'visible' ? [start, c.t, c.panel, c.value] : [start, c.t, c.panel];
    }),
  ]);

const JUNK = [
  '{',
  '}',
  '"',
  '[$X360]',
  '[',
  ' // ',
  '\r\n',
  ' event ',
  ' Animate ',
  ' "',
  ' RunEvent ',
  '',
  ' 1 ',
  '/',
  ' ﻿',
  'é',
];

function broken(text: string, d: Dice): string {
  for (let i = d.upTo(4); i >= 0; i--) {
    const at = d.upTo(text.length + 1);
    text = text.slice(0, at) + d.pick(JUNK) + text.slice(at + (d.next() < 0.5 ? d.upTo(12) : 0));
  }
  return text;
}

const CURVES = ['Linear', 'Accel', 'deaccel', 'SPLINE', 'Linear', 'Pulse', 'Flicker', 'Gain', 'Bias', 'Bounce'];
const TARGETS: Record<string, readonly string[]> = {
  Alpha: ['0', '255', '40.5', ' 128 ', '-20', 'x', '.5'],
  FgColor: ['White', '255 0 0 255', 'TanLight', '10 20 30', 'nope', 'HudBlack'],
  TextColor: ['Red', '0 0 0 0'],
  BgColor: ['Black', '1 2 3 4', ''],
  Position: ['r10 20', 'c-50 c12.5', '10', '5 r-3.25', ' 1  2 ', 'x 7', '1. 2'],
  XPos: ['C-20', '300', 'f3'],
  ypos: ['r0', '-.5', '+4'],
  Size: ['40 f2', 'f0 F10', '20 x', '7 8 9'],
  Wide: ['285', 'f20', 'p0.5'],
  tall: ['0', '19.75'],
  Blur: ['5'],
};

/** A script of a few events about a few panels, so that they get in each other's way. */
function invented(d: Dice): string {
  const panels = [d.pick(LOOK), d.pick(LOOK), 'HudPlayerHealth', 'nobody'];
  const events = ['A', 'b', 'Loop', 'Long Name'];
  const quote = (text: string) => (/\s|^$/.test(text) || d.next() < 0.5 ? `"${text}"` : text);
  const time = () => d.pick(['0', '0.0', '0', '.1', '0.25', '0.4', '1', '0.05', '1.5', `${d.upTo(300) / 97}`, '-0.1']);
  /** One that runs an earlier event waits before it, or it would fill the queue, which Rust keeps short. */
  const command = (from: number) => {
    const panel = quote(d.pick(panels));
    const variable = d.pick(Object.keys(TARGETS));
    const event = quote(d.pick(events));
    const curve = d.pick(CURVES);
    const param = /^(pulse|flicker|gain|bias)$/i.test(curve)
      ? ` ${d.pick(['0.1', '0.5', '0.9', '1', '2', '3', '0', '-1'])}`
      : '';
    const to = d.upTo(events.length);
    const run = `${quote(events[to]!)} ${to > from ? time().replace('-', '') : d.pick(['.1', '0.25', '1', '0.05'])}`;
    const animate = `Animate ${panel} ${variable} ${quote(d.pick(TARGETS[variable]!))} ${curve}${param} ${time()} ${time()}`;
    return d.pick([
      animate,
      animate,
      animate,
      animate,
      `RunEvent ${run}`,
      `RunEventChild ${panel} ${run}`,
      `StopEvent ${event} ${time()}`,
      `StopAnimation ${panel} ${variable} ${time()}`,
      `StopPanelAnimations ${panel} ${time()}`,
      `SetVisible ${panel} ${d.pick(['0', '1'])} ${time()}`,
      `PlaySound ${time()} "a.wav"`,
    ]);
  };
  return events
    .map(
      (name, i) => `event ${quote(name)}\n{\n${Array.from({ length: 1 + d.upTo(5) }, () => command(i)).join('\n')}\n}`,
    )
    .join('\n');
}

const schemes = new Map<string, Scheme>();
function schemeFor(env: CondEnvName): Scheme {
  const had = schemes.get(env) ?? parseScheme(base('resource/clientscheme.res')!, COND_ENVS[env]);
  schemes.set(env, had);
  return had;
}

function run(d: Dice, i: number): Case | undefined {
  const own = d.next() < 0.6;
  let script = own ? invented(d) : undefined;
  if (script && d.next() < 0.2) script = broken(script, d);
  const parsed = whole(script === undefined ? GAME : parseAnimScript(script));
  const env = d.pick(Object.keys(COND_ENVS) as CondEnvName[]);
  const minmode = d.next() < 0.3;
  const page = d.pick(PAGES).id;
  const files = PAGES.find((p) => p.id === page)!.files;
  const panels = panelProps(files, base, COND_ENVS[env], minmode);
  const ctl = new AnimController(parsed, animEnvFor(panels, schemeFor(env)));
  const names = [...parsed.events.keys(), 'none'];
  // The game's own pulses are for ever, so some of them are among those started.
  const some = own
    ? names
    : [d.pick(NAMES), d.pick(NAMES), d.pick(NAMES), 'HudHealthBonusPulse', 'HudHealthBonusPulseStop'];
  const exact = !/pulse|gain|bias|bounce/i.test(script ?? 'pulse');
  const acts: [string, string | number, number?][] = [];
  const got: unknown[] = [];
  let now = d.upTo(1000) / 7;
  const props = propsFromMap({ xpos: '10', wide: 'f0', FgColor: 'Red', other: 'keep' });
  for (let n = 4 + d.upTo(i % 10 ? 10 : 40); n > 0; n--) {
    const roll = d.next();
    let said: unknown;
    if (roll < 0.35) {
      const name = d.pick(some);
      acts.push(['fire', name, now]);
      said = ctl.fire(name, now);
    } else if (roll < 0.4) {
      const name = d.pick(some);
      acts.push(['stop', name]);
      ctl.stop(name);
    } else if (roll < 0.42) {
      acts.push(['reset', '']);
      ctl.reset();
    } else {
      now += d.pick([0, 0.033, 0.033, 0.1, 0.25, d.next(), d.next() * 5]);
      acts.push(['advance', now]);
      said = ctl.advance(now);
    }
    // A broken one may still fill it.
    if ((ctl as unknown as { sched: unknown[] }).sched.length > 1000) return undefined;
    const looks = snapshotOf(ctl);
    const style = animStyle(looks);
    const num = exact ? exactly : nearly;
    got.push([
      said ?? null,
      ctl.busy,
      [...looks]
        .sort(([a], [b]) => (a < b ? -1 : 1))
        .map(([name, look]) => {
          const dressed = style!('f.res', name.toUpperCase(), props);
          return [
            name,
            Object.fromEntries(Object.entries(look).map(([channel, v]) => [channel, shown(v!, num)])),
            dressed.keys().map((key) => [key, dressed.get(key)]),
          ];
        }),
    ]);
  }
  return { ask: { run: script ?? null, exact, env, minmode, page, acts }, got };
}

export function* cases(count: number): Generator<Case> {
  yield { ask: { file: SCRIPT }, got: listed(GAME) };
  yield {
    ask: { hud: { [MANIFEST]: base(MANIFEST) } },
    got: listed(
      mergeScripts(
        manifestFiles(base(MANIFEST))
          .flatMap((file) => base(file) ?? [])
          .map(parseAnimScript),
      ),
    ),
  };
  for (let i = 2; i < count; i++) {
    const d = dice(i * 6007 + 5);
    if (i % 5 === 0) {
      const text = broken(d.next() < 0.5 ? invented(d) : d.pick(BLOCKS) + d.pick(BLOCKS), d);
      yield { ask: { text }, got: listed(whole(parseAnimScript(text))) };
    } else if (i % 25 === 1) {
      // Scripts of one HUD, of which a later one has some events of an earlier one again.
      const hud: Record<string, string> = {
        a: invented(d),
        'b/c': invented(d).replace('"b"', 'New'),
        d: d.pick(BLOCKS),
      };
      const list = Array.from(
        { length: d.upTo(5) },
        () => `"${d.pick(['file', 'File', 'x'])}" "${d.pick(['a', 'b\\c', 'd', 'gone', ''])}"`,
      );
      hud[MANIFEST] = broken(`manifest\n{\n${list.join('\n')}\n}`, d);
      const scripts = manifestFiles(hud[MANIFEST]).flatMap((file) => hud[file] ?? []);
      yield { ask: { hud }, got: scripts.length ? listed(whole(mergeScripts(scripts.map(parseAnimScript)))) : null };
    } else {
      const one = run(d, i);
      if (one) yield one;
    }
  }
}
