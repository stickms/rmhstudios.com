/**
 * Keelsong's screen: the canvas, the menus and the HUD. The 3D picture is owned by `scene/stage.ts`; React draws only
 * the interface, at ten updates a second.
 */
import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { BUOY, DIVER, LANTERN_GOAL, UPGRADES, UPGRADE_IDS, type UpgradeId } from '../engine/config';
import type { WorldEvent } from '../engine/types';
import { SoloDriver, type Driver, type DriverSink } from '../net/driver';
import type { JoinRequest } from '../net/protocol';
import { Sound } from './audio';
import { buoyFull, canShop, compass, danger, promptFor, type MarkKind, type Prompt } from './hud';
import { useGameSession } from '@/hooks/useGameSession';
import { Input, type Press } from './input';
import { EXHIBITS, SAILS, Stage, type Exhibit, type Quality, type View } from './scene/stage';
import './keelsong.css';

export type JoinCrew = (req: JoinRequest, sink: DriverSink) => Promise<Driver>;

export interface KeelsongProps {
  /** Reaches the hub. Left out where there is no hub to reach (a preview build), which hides the crew menu. */
  joinCrew?: JoinCrew;
  quality?: Quality;
  /** Reduced motion: no drifting title camera, no shake. */
  still?: boolean;
  /** Called with the stage once it is up. Tests and the film script drive the scene through it. */
  onStage?: (stage: Stage, input: Input) => void;
}

type Screen = 'loading' | 'failed' | 'title' | 'guide' | 'play' | 'pause';
interface Toast {
  id: number;
  text: string;
  tone: 'good' | 'bad' | 'plain';
}

const hex = (n: number): string => `#${n.toString(16).padStart(6, '0')}`;

const MARKS: Record<MarkKind, string> = {
  home: 'M12 2 20 9v13H4V9Z M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z',
  bloom: 'M12 1 16 9v13H8V9Z',
  keel: 'M2 20C7 18 8 9 6 3c8 3 13 9 16 17Z',
  rake: 'M2 7h20v6H2Z M4 15h2v7H4Z M11 15h2v7h-2Z M18 15h2v7h-2Z',
  moth: 'M12 9C9 2 2 3 1 8c0 6 6 7 9 6l2 8 2-8c3 1 9 0 9-6-1-5-8-6-11 1Z',
  mate: 'M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Z',
  reef: 'M2 21 8 6l4 8 4-11 6 18Z',
};
const MARK_COLOR: Record<MarkKind, string> = {
  home: 'var(--ks-gold)',
  bloom: 'var(--ks-salt)',
  keel: 'var(--ks-coral)',
  rake: 'var(--ks-ink)',
  moth: 'var(--ks-ink)',
  mate: 'var(--ks-ink)',
  reef: 'var(--ks-soft)',
};

export function KeelsongGame({ joinCrew, quality = 'high', still = false, onStage }: KeelsongProps) {
  const { t } = useTranslation('c-keelsong');
  const { t: shared } = useTranslation('shared');
  const canvas = useRef<HTMLCanvasElement>(null);
  const stage = useRef<Stage | null>(null);
  const input = useRef<Input | null>(null);
  const sound = useRef<Sound | null>(null);
  const driver = useRef<Driver | null>(null);
  const [screen, setScreen] = useState<Screen>('loading');
  const [progress, setProgress] = useState(0);
  const [view, setView] = useState<View | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [exhibit, setExhibit] = useState<Exhibit>('keelback');
  const [muted, setMuted] = useState(false);
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);
  const [name, setName] = useState('');
  const [code, setCode] = useState('');
  const [touch] = useState(() => typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches);
  const screenRef = useRef(screen);
  screenRef.current = screen;

  const say = useCallback((text: string, tone: Toast['tone'] = 'plain') => {
    const id = Math.random();
    setToasts((all) => [...all.slice(-2), { id, text, tone }]);
    setTimeout(() => setToasts((all) => all.filter((x) => x.id !== id)), 5200);
  }, []);

  const onEvent = useCallback(
    (e: WorldEvent) => {
      const mine = 'who' in e && e.who === driver.current?.id;
      switch (e.e) {
        case 'join':
          if (!driver.current?.code) return;
          return say(t('joined', { defaultValue: '{{name}} joined the crew', name: e.name }));
        case 'leave':
          return say(t('left', { defaultValue: '{{name}} left', name: e.name }));
        case 'bank':
          return say(t('banked', { defaultValue: '{{count}} salt banked', count: e.salt }), 'good');
        case 'dew':
          return mine ? say(t('drank', { defaultValue: 'Dew collected. Water restored' }), 'good') : undefined;
        case 'swallowed':
          return say(
            mine
              ? t('you-swallowed', { defaultValue: 'The keelback took you. {{count}} salt lost', count: e.lost })
              : t('mate-swallowed', { defaultValue: 'The keelback took {{name}}', name: e.name }),
            'bad',
          );
        case 'thirst':
          return say(
            mine
              ? t('you-thirst', { defaultValue: 'Your water ran out' })
              : t('mate-thirst', { defaultValue: '{{name}} ran out of water', name: e.name }),
            'bad',
          );
        case 'squall':
          return say(
            mine
              ? t('you-squall', { defaultValue: 'The glass squall cut you down' })
              : t('mate-squall', { defaultValue: 'The squall took {{name}}', name: e.name }),
            'bad',
          );
        case 'rakeLost':
          return say(t('rake-lost', { defaultValue: 'The rake was swallowed. A new one is being built' }), 'bad');
        case 'rakeBack':
          return say(t('rake-back', { defaultValue: 'A new rake is ready at the outpost' }));
        case 'squallSoon':
          return say(t('squall-soon', { defaultValue: 'Glass squall in 25 seconds. Find coral' }), 'bad');
        case 'lantern':
          return say(t('lantern-lit', { defaultValue: 'The great lantern is lit. Expedition complete' }), 'good');
        case 'built':
          return say(t('built', { defaultValue: '{{name}} built an upgrade for the crew', name: e.name }), 'good');
        case 'denied':
          if (!mine) return;
          return say(
            e.why === 'full'
              ? t('satchel-full', { defaultValue: 'Satchel full' })
              : t('not-enough', { defaultValue: 'Not enough banked salt' }),
          );
        default:
      }
    },
    [say, t],
  );
  const onEventRef = useRef(onEvent);
  onEventRef.current = onEvent;

  const press = useCallback((p: Press) => {
    const d = driver.current;
    if (!d) return;
    if (p === 'menu') {
      input.current?.release();
      if (input.current) input.current.enabled = false;
      return setScreen('pause');
    }
    if (p === 'use' || p === 'hook' || p === 'buoy') return d.act({ a: p });
    if (p === 'shop4') return d.act({ a: 'buyBuoy' });
    d.act({ a: 'buy', id: UPGRADE_IDS[Number(p.slice(4)) - 1]! });
  }, []);

  // A crew's world runs on without this player, so only a solo expedition stops when the page is hidden.
  useGameSession({
    id: 'keelsong',
    active: screen === 'play',
    onPause: () => {
      if (!driver.current?.code) press('menu');
    },
  });

  // The stage lives as long as the component. The frame loop stops while the tab is hidden and ends on unmount.
  useEffect(() => {
    const el = canvas.current!;
    let raf = 0;
    let last = 0;
    let gone = false;
    let hudAt = 0;
    const inp = new Input(el, (p) => press(p));
    const snd = new Sound();
    let st: Stage;
    try {
      st = new Stage(el, inp, snd, quality);
    } catch {
      setScreen('failed');
      return () => inp.dispose();
    }
    st.still = still;
    st.onEvent = (e) => onEventRef.current(e);
    input.current = inp;
    sound.current = snd;
    stage.current = st;
    const loop = (now: number): void => {
      raf = requestAnimationFrame(loop);
      const dt = Math.min(0.1, (now - last) / 1000 || 0.016);
      last = now;
      if (screenRef.current === 'pause' && !driver.current?.code) return;
      st.frame(dt);
      if (now - hudAt > 100) {
        hudAt = now;
        if (screenRef.current === 'play') setView(st.view());
      }
    };
    const wake = (): void => {
      cancelAnimationFrame(raf);
      raf = 0;
      last = performance.now();
      if (!document.hidden && !gone) raf = requestAnimationFrame(loop);
      else inp.clear();
    };
    const size = new ResizeObserver(() => st.resize());
    void st
      .load((k) => !gone && setProgress(k))
      .then(() => {
        if (gone) return;
        size.observe(el);
        document.addEventListener('visibilitychange', wake);
        // The title is drawn over a quiet World of its own.
        title();
        setScreen('title');
        onStage?.(st, inp);
        wake();
      });
    const title = (): void => {
      st.reset();
      const quiet = new SoloDriver(
        '',
        { snapshot: (s) => st.receive({ ...s, divers: [], events: [] }), link: () => {} },
        7,
      );
      quiet.world.leave('solo');
      st.driver = quiet;
    };
    titleRef.current = title;
    return () => {
      gone = true;
      cancelAnimationFrame(raf);
      document.removeEventListener('visibilitychange', wake);
      size.disconnect();
      driver.current?.close();
      driver.current = null;
      inp.dispose();
      snd.close();
      st.dispose();
    };
  }, [onStage, press, quality, still]);
  const titleRef = useRef<() => void>(() => {});

  const enter = (d: Driver): void => {
    driver.current = d;
    stage.current!.driver = d;
    input.current!.enabled = true;
    setView(null);
    setScreen('play');
    canvas.current?.focus();
  };
  const sink = (): DriverSink => ({
    snapshot: (s) => stage.current?.receive(s),
    link: (state) => {
      if (state === 'lost') say(t('link-lost', { defaultValue: 'Connection lost. Reconnecting' }), 'bad');
      if (state === 'outdated')
        say(t('link-old', { defaultValue: 'A new version is out. Reload to keep playing' }), 'bad');
      if (state === 'gone') {
        quit();
        setNote(t('err-gone', { defaultValue: "That crew's world has closed. Start another or join any open crew" }));
      }
    },
  });
  const solo = (): void => {
    sound.current?.start();
    stage.current!.reset();
    enter(new SoloDriver(name.trim() || t('diver', { defaultValue: 'Diver' }), sink()));
  };
  const crew = async (req: JoinRequest): Promise<void> => {
    if (!joinCrew || busy) return;
    sound.current?.start();
    setBusy(true);
    setNote('');
    try {
      stage.current!.reset();
      enter(await joinCrew({ ...req, name: name.trim() }, sink()));
    } catch (err) {
      titleRef.current();
      const why = (err as { why?: string }).why;
      setNote(
        why === 'missing'
          ? t('err-missing', { defaultValue: 'No crew has that code. Check it and try again' })
          : why === 'full'
            ? t('err-full', { defaultValue: 'That crew is full. Start another or join any open crew' })
            : why === 'outdated'
              ? t('link-old', { defaultValue: 'A new version is out. Reload to keep playing' })
              : t('err-offline', { defaultValue: 'The crew server did not answer. Try again, or play alone' }),
      );
    } finally {
      setBusy(false);
    }
  };
  const quit = (): void => {
    driver.current?.close();
    driver.current = null;
    setToasts([]);
    titleRef.current();
    setScreen('title');
  };
  const show = (id: Exhibit | null): void => {
    stage.current!.exhibit = id;
    if (id) setExhibit(id);
    setScreen(id ? 'guide' : 'title');
  };
  const toggleSound = (): void => {
    sound.current?.start();
    sound.current?.mute(!muted);
    setMuted(!muted);
  };

  const soundButton = (
    <button type="button" className="ks-btn" aria-pressed={!muted} onClick={toggleSound}>
      {muted ? t('sound-off', { defaultValue: 'Sound off' }) : t('sound-on', { defaultValue: 'Sound on' })}
    </button>
  );

  return (
    <div className="ks" data-touch={touch || undefined}>
      <canvas
        ref={canvas}
        data-jelly-zone="playfield"
        tabIndex={-1}
        aria-label={t('canvas', { defaultValue: 'The dry sea floor' })}
      />

      {screen === 'loading' && (
        <div className="ks-title" role="status">
          <h1>Keelsong</h1>
          <p className="ks-num">
            {t('raising', { defaultValue: 'Raising the dunes, {{percent}}%', percent: Math.round(progress * 100) })}
          </p>
        </div>
      )}
      {screen === 'failed' && (
        <div className="ks-title" role="alert">
          <h1>Keelsong</h1>
          <p>
            {t('no-gl', {
              defaultValue:
                'This browser could not start 3D graphics. Turn on hardware acceleration, or open the page in another browser.',
            })}
          </p>
        </div>
      )}

      {screen === 'title' && (
        <div className="ks-title">
          <h1>Keelsong</h1>
          <p>
            {t('pitch', {
              defaultValue:
                'The sea dried up and left its salt singing. Cut it, haul it home, and be off the sand before the keelback hears you.',
            })}
          </p>
          <div className="ks-row">
            <button type="button" className="ks-btn" data-main onClick={solo}>
              {t('play-alone', { defaultValue: 'Play alone' })}
            </button>
            {joinCrew && (
              <>
                <button type="button" className="ks-btn" disabled={busy} onClick={() => void crew({})}>
                  {busy
                    ? t('joining', { defaultValue: 'Joining' })
                    : t('join-open', { defaultValue: 'Join open crew' })}
                </button>
                <button type="button" className="ks-btn" disabled={busy} onClick={() => void crew({ hidden: true })}>
                  {t('start-private', { defaultValue: 'Start private crew' })}
                </button>
              </>
            )}
            <button type="button" className="ks-btn" onClick={() => show('keelback')}>
              {t('guide', { defaultValue: 'Field guide' })}
            </button>
            {soundButton}
            <a className="ks-btn" href="/games">
              {shared('back-to-games', { defaultValue: 'Back to games' })}
            </a>
          </div>
          {joinCrew && (
            <form
              className="ks-row"
              onSubmit={(e) => {
                e.preventDefault();
                if (code.trim()) void crew({ code: code.trim() });
              }}
            >
              <input
                id="ks-name"
                className="ks-field"
                value={name}
                maxLength={24}
                onChange={(e) => setName(e.target.value)}
                aria-label={t('name', { defaultValue: 'Your name' })}
                placeholder={t('name', { defaultValue: 'Your name' })}
              />
              <input
                id="ks-code"
                className="ks-field"
                value={code}
                maxLength={8}
                autoCapitalize="characters"
                onChange={(e) => setCode(e.target.value.toUpperCase())}
                aria-label={t('code', { defaultValue: 'Crew code' })}
                placeholder={t('code', { defaultValue: 'Crew code' })}
              />
              <button type="submit" className="ks-btn" disabled={busy || !code.trim()}>
                {t('join-code', { defaultValue: 'Join by code' })}
              </button>
            </form>
          )}
          <div className="ks-note" role="status">
            {note}
          </div>
        </div>
      )}

      {screen === 'guide' && <Guide id={exhibit} onPick={show} />}

      {screen === 'play' && view && (
        <Hud view={view} code={driver.current?.code ?? ''} touch={touch} act={press} input={input.current!} />
      )}

      {screen === 'play' && (
        <div className="ks-toasts" role="status" aria-live="polite">
          {toasts.map((x) => (
            <div key={x.id} className="ks-panel" data-tone={x.tone}>
              {x.text}
            </div>
          ))}
        </div>
      )}

      {screen === 'pause' && (
        <div className="ks-pause" role="dialog" aria-modal="true" aria-label={t('paused', { defaultValue: 'Paused' })}>
          <h2>{t('paused', { defaultValue: 'Paused' })}</h2>
          <Keys />
          <div className="ks-row">
            <button
              type="button"
              className="ks-btn"
              data-main
              autoFocus
              onClick={() => {
                input.current!.enabled = true;
                setScreen('play');
                canvas.current?.focus();
              }}
            >
              {t('resume', { defaultValue: 'Resume' })}
            </button>
            {soundButton}
            <button type="button" className="ks-btn" onClick={quit}>
              {t('leave', { defaultValue: 'Leave expedition' })}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

function Keys() {
  const { t } = useTranslation('c-keelsong');
  const rows: [string, string][] = [
    ['W A S D', t('k-move', { defaultValue: 'Move. In a moth, W flies where you look' })],
    ['Shift', t('k-run', { defaultValue: 'Run (loud), or fly faster' })],
    ['C', t('k-sneak', { defaultValue: 'Walk softly, or sink' })],
    ['Space', t('k-up', { defaultValue: 'Jump, or climb' })],
    ['F', t('k-cut', { defaultValue: 'Hold to cut salt. The mouse button works too' })],
    ['E', t('k-use', { defaultValue: 'Board, step out, drink, empty the rake' })],
    ['G', t('k-hook', { defaultValue: 'Hook or drop the rake from a moth' })],
    ['B', t('k-buoy', { defaultValue: 'Set a bell buoy to draw the keelback away' })],
  ];
  return (
    <dl>
      {rows.map(([k, v]) => (
        <div key={k} style={{ display: 'contents' }}>
          <dt>
            <kbd>{k}</kbd>
          </dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

function Guide({ id, onPick }: { id: Exhibit; onPick: (id: Exhibit | null) => void }) {
  const { t } = useTranslation('c-keelsong');
  const text: Record<Exhibit, [string, string]> = {
    keelback: [
      t('g-keelback', { defaultValue: 'Keelback' }),
      t('g-keelback-text', {
        defaultValue:
          'Ninety metres of plate with a skull like a ship’s bow. It swims under open sand, steers by sound and cannot dig through coral. Fins on the surface mean it has heard you.',
      }),
    ],
    moth: [
      t('g-moth', { defaultValue: 'Mothwing' }),
      t('g-moth-text', {
        defaultValue:
          'A two-seat skiff hung under four beating cloth wings. Sunlight and the outpost charge it. It is silent above nine metres and strong enough to sling a rake.',
      }),
    ],
    rake: [
      t('g-rake', { defaultValue: 'Rake' }),
      t('g-rake-text', {
        defaultValue:
          'Drop it by a bloom and it combs salt faster than any diver, for as long as you dare. Nothing on the sand is louder. Lift it out before the fins arrive.',
      }),
    ],
    diver: [
      t('g-diver', { defaultValue: 'Salt diver' }),
      t('g-diver-text', {
        defaultValue:
          'Brass helmet, waxed coat, sixty measures of salt at most. Footsteps carry through sand. Walk softly or stay on coral.',
      }),
    ],
    bloom: [
      t('g-bloom', { defaultValue: 'Salt bloom' }),
      t('g-bloom-text', {
        defaultValue:
          'What the sea left behind. The needles hum in a chord you can follow by ear, and cutting them makes the ground ring.',
      }),
    ],
    buoy: [
      t('g-buoy', { defaultValue: 'Bell buoy' }),
      t('g-buoy-text', {
        defaultValue:
          'Rings for twenty-six seconds, louder than a rake. Set it far from your crew and the keelback will go there first.',
      }),
    ],
  };
  return (
    <div className="ks-guide">
      <h2>{text[id][0]}</h2>
      <p>{text[id][1]}</p>
      <div className="ks-row">
        {EXHIBITS.map((x) => (
          <button key={x} type="button" className="ks-btn" aria-pressed={x === id} onClick={() => onPick(x)}>
            {text[x][0]}
          </button>
        ))}
        <button type="button" className="ks-btn" data-main onClick={() => onPick(null)}>
          {t('back', { defaultValue: 'Back' })}
        </button>
      </div>
    </div>
  );
}

function Bar({ label, value, k, color }: { label: string; value: string; k: number; color: string }) {
  return (
    <div className="ks-bar">
      <span>{label}</span>
      <span className="ks-num">{value}</span>
      <i>
        <b style={{ width: `${Math.max(0, Math.min(1, k)) * 100}%`, background: color }} />
      </i>
    </div>
  );
}

function Hud({
  view,
  code,
  touch,
  act,
  input,
}: {
  view: View;
  code: string;
  touch: boolean;
  act: (p: Press) => void;
  input: Input;
}) {
  const { t } = useTranslation('c-keelsong');
  const { snap, me } = view;
  const mood = danger(view);
  const prompt = promptFor(view);
  const flying = me.st === 'pilot';
  const waterMax = snap.built.includes('flask') ? DIVER.water * 1.6 : DIVER.water;
  const prompts: Record<Exclude<Prompt, null>, [string, string]> = {
    cut: ['F', t('p-cut', { defaultValue: 'Hold to cut salt' })],
    full: ['', t('p-full', { defaultValue: 'Satchel full. Bank it at the outpost' })],
    board: ['E', t('p-board', { defaultValue: 'Board the mothwing' })],
    ride: ['E', t('p-ride', { defaultValue: 'Ride along' })],
    empty: ['E', t('p-empty', { defaultValue: 'Empty the rake' })],
    dew: ['E', t('p-dew', { defaultValue: 'Drink the dew' })],
    takeoff: ['Space', t('p-takeoff', { defaultValue: 'Take off. E to step out' })],
    land: ['C', t('p-land', { defaultValue: 'Sink to land' })],
    hook: ['G', t('p-hook', { defaultValue: 'Hook the rake' })],
    drop: ['G', t('p-drop', { defaultValue: 'Drop the rake here' })],
    dead: ['', t('p-dead', { defaultValue: 'Charge spent. Gliding down' })],
  };
  const moods = {
    calm: t('m-calm', { defaultValue: 'Sand is quiet' }),
    listening: t('m-listening', { defaultValue: 'Something is listening' }),
    hunting: t('m-hunting', { defaultValue: 'Keelback hunting' }),
    under: t('m-under', { defaultValue: 'It is under you' }),
    breach: t('m-breach', { defaultValue: 'Breach' }),
  };
  const markNames: Record<MarkKind, string> = {
    home: t('mk-home', { defaultValue: 'Outpost' }),
    bloom: t('mk-bloom', { defaultValue: 'Salt bloom' }),
    keel: t('mk-keel', { defaultValue: 'Keelback' }),
    rake: t('mk-rake', { defaultValue: 'Rake' }),
    moth: t('mk-moth', { defaultValue: 'Mothwing' }),
    mate: t('mk-mate', { defaultValue: 'Crewmate' }),
    reef: t('mk-reef', { defaultValue: 'Reef' }),
  };
  // The song line: one drawn wave whose height is how loud this diver is.
  const amp = 1 + view.noise * 11;
  let wave = 'M0 13';
  for (let x = 2; x <= 192; x += 2)
    wave += `L${x} ${(13 + Math.sin(x * 0.27 + snap.t * 9) * Math.sin(x * 0.0164 * Math.PI * 0.32 * 3.14) * amp).toFixed(1)}`;
  const mates = snap.divers.filter((d) => d.id !== me.id);

  return (
    <div className="ks-hud">
      <div className="ks-compass ks-panel">
        {compass(view).map((m) => (
          <div key={m.key} className="ks-mark ks-num" style={{ left: `${50 + m.at * 45}%` }}>
            <svg
              viewBox="0 0 24 24"
              fill={m.c === undefined ? MARK_COLOR[m.kind] : hex(SAILS[m.c % SAILS.length]!)}
              fillRule="evenodd"
              role="img"
              aria-label={markNames[m.kind]}
            >
              <path d={MARKS[m.kind]} />
            </svg>
            {m.metres}
          </div>
        ))}
      </div>
      <div className="ks-corner">
        <button type="button" className="ks-btn" onClick={() => act('menu')}>
          {t('menu', { defaultValue: 'Menu' })}
        </button>
      </div>
      {me.st !== 'down' && !flying && <div className="ks-aim" />}

      <div className="ks-vitals ks-panel">
        <Bar
          label={t('health', { defaultValue: 'Health' })}
          value={String(Math.ceil(me.hp))}
          k={me.hp / DIVER.health}
          color="var(--ks-coral)"
        />
        <Bar
          label={t('water', { defaultValue: 'Water' })}
          value={String(Math.ceil(me.water))}
          k={me.water / waterMax}
          color="var(--ks-water)"
        />
        {flying ? (
          <Bar
            label={t('charge', { defaultValue: 'Wing charge' })}
            value={String(Math.ceil(snap.moths[me.moth]?.charge ?? 0))}
            k={(snap.moths[me.moth]?.charge ?? 0) / 100}
            color="var(--ks-gold)"
          />
        ) : (
          <Bar
            label={t('salt', { defaultValue: 'Salt' })}
            value={`${Math.floor(me.salt)} / ${DIVER.satchel}`}
            k={me.salt / DIVER.satchel}
            color="var(--ks-salt)"
          />
        )}
        {!touch && (
          <span style={{ fontSize: 14 }}>{t('buoys', { defaultValue: 'Bell buoys: {{count}}', count: me.buoys })}</span>
        )}
      </div>

      <div className="ks-crew ks-panel">
        {t('lantern', { defaultValue: 'Lantern fuel' })}
        <strong className="ks-num">
          {snap.total} / {LANTERN_GOAL}
        </strong>
        <span className="ks-num">{t('spend', { defaultValue: '{{count}} salt to spend', count: snap.bank })}</span>
        {code && (
          <div style={{ marginTop: 6 }}>
            {t('crew-code', { defaultValue: 'Crew code' })} <b>{code}</b>
          </div>
        )}
        {mates.length > 0 && (
          <ul>
            {mates.map((d) => (
              <li key={d.id}>
                <i style={{ background: hex(SAILS[d.c % SAILS.length]!) }} />
                {d.name}
                <span>
                  {d.st === 'down'
                    ? t('s-down', { defaultValue: 'Down' })
                    : d.st === 'foot'
                      ? t('s-foot', { defaultValue: 'On foot' })
                      : t('s-fly', { defaultValue: 'Flying' })}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>

      <div className="ks-song ks-panel" data-danger={mood}>
        <svg viewBox="0 0 192 26" preserveAspectRatio="none" aria-hidden="true">
          <path d={wave} fill="none" stroke={mood === 'calm' ? 'var(--ks-salt)' : 'var(--ks-coral)'} strokeWidth="2" />
        </svg>
        {moods[mood]}
      </div>

      {me.st === 'down' ? (
        <div className="ks-under">
          {t('down', { defaultValue: 'Lost to the sand' })}
          <small className="ks-num">
            {t('respawn', { defaultValue: 'Back at the outpost in {{count}}', count: Math.max(1, Math.ceil(me.wait)) })}
          </small>
        </div>
      ) : (
        mood === 'under' && (
          <div className="ks-under">
            {flying ? t('climb', { defaultValue: 'Climb' }) : t('run', { defaultValue: 'Run' })}
            <small>{t('under-text', { defaultValue: 'The ground is opening' })}</small>
          </div>
        )
      )}
      {prompt && mood !== 'under' && (
        <div className="ks-prompt ks-panel">
          {prompts[prompt][0] && <kbd>{prompts[prompt][0]}</kbd>}
          {prompts[prompt][1]}
        </div>
      )}
      {canShop(view) && <Shop view={view} act={act} folds={touch} />}
      {touch && <TouchPads input={input} act={act} flying={flying} />}
    </div>
  );
}

/** `folds`: on a phone the list would cover the view, so it opens from its heading. */
function Shop({ view, act, folds }: { view: View; act: (p: Press) => void; folds: boolean }) {
  const [open, setOpen] = useState(!folds);
  const { t } = useTranslation('c-keelsong');
  const { snap } = view;
  const goods: Record<UpgradeId, [string, string]> = {
    cutter: [
      t('u-cutter', { defaultValue: 'Felted cutter' }),
      t('u-cutter-text', { defaultValue: 'Cutting is half as loud' }),
    ],
    flask: [t('u-flask', { defaultValue: 'Deep flask' }), t('u-flask-text', { defaultValue: 'Carry 60% more water' })],
    wings: [
      t('u-wings', { defaultValue: 'Storm wings' }),
      t('u-wings-text', { defaultValue: 'Faster, and steady in a squall' }),
    ],
  };
  return (
    <div className="ks-shop ks-panel" data-open={open || undefined}>
      {folds ? (
        <button type="button" className="ks-fold" aria-expanded={open} onClick={() => setOpen(!open)}>
          {t('workshop', { defaultValue: 'Workshop' })}
        </button>
      ) : (
        <h3>{t('workshop', { defaultValue: 'Workshop' })}</h3>
      )}
      {open &&
        UPGRADE_IDS.map((id, i) => {
          const done = snap.built.includes(id);
          return (
            <button
              key={id}
              type="button"
              disabled={done || snap.bank < UPGRADES[id]}
              onClick={() => act(`shop${i + 1}` as Press)}
            >
              <kbd>{i + 1}</kbd>
              <span>
                <b>{goods[id][0]}</b>
                <small>{goods[id][1]}</small>
              </span>
              <span className="ks-num">{done ? t('built-label', { defaultValue: 'Built' }) : UPGRADES[id]}</span>
            </button>
          );
        })}
      {open && (
        <button type="button" disabled={buoyFull(view) || snap.bank < BUOY.cost} onClick={() => act('shop4')}>
          <kbd>4</kbd>
          <span>
            <b>{t('u-buoy', { defaultValue: 'Bell buoy' })}</b>
            <small>{t('u-buoy-text', { defaultValue: 'Draws the keelback away' })}</small>
          </span>
          <span className="ks-num">{BUOY.cost}</span>
        </button>
      )}
    </div>
  );
}

function TouchPads({ input, act, flying }: { input: Input; act: (p: Press) => void; flying: boolean }) {
  const { t } = useTranslation('c-keelsong');
  const [knob, setKnob] = useState({ x: 0, y: 0 });
  const [held, setHeld] = useState({ run: false, down: false });
  const stick = (e: ReactPointerEvent<HTMLDivElement>): void => {
    if (e.type === 'pointerdown') e.currentTarget.setPointerCapture(e.pointerId);
    else if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    const r = e.currentTarget.getBoundingClientRect();
    let x = (e.clientX - r.left - r.width / 2) / 46;
    let y = (e.clientY - r.top - r.height / 2) / 46;
    const n = Math.hypot(x, y);
    if (n > 1) {
      x /= n;
      y /= n;
    }
    setKnob({ x, y });
    input.touch.side = x;
    input.touch.fwd = -y;
  };
  const drop = (): void => {
    setKnob({ x: 0, y: 0 });
    input.touch.side = input.touch.fwd = 0;
  };
  const hold = (key: 'up' | 'cut' | 'down') => ({
    onPointerDown: (e: ReactPointerEvent<HTMLButtonElement>) => {
      e.currentTarget.setPointerCapture(e.pointerId);
      input.touch[key] = true;
    },
    onPointerUp: () => (input.touch[key] = false),
    onPointerCancel: () => (input.touch[key] = false),
  });
  const flip = (key: 'run' | 'down') => () => {
    input.touch[key] = !held[key];
    setHeld({ ...held, [key]: !held[key] });
  };
  return (
    <>
      <div className="ks-stick" onPointerDown={stick} onPointerMove={stick} onPointerUp={drop} onPointerCancel={drop}>
        <i style={{ transform: `translate(${knob.x * 40}px, ${knob.y * 40}px)` }} />
      </div>
      <div className="ks-pads">
        <button type="button" onClick={() => act('buoy')}>
          {t('t-buoy', { defaultValue: 'Buoy' })}
        </button>
        <button type="button" onClick={() => act('hook')} disabled={!flying}>
          {t('t-hook', { defaultValue: 'Hook' })}
        </button>
        <button type="button" onClick={() => act('use')}>
          {t('t-use', { defaultValue: 'Use' })}
        </button>
        <button type="button" data-on={held.run} aria-pressed={held.run} onClick={flip('run')}>
          {flying ? t('t-fast', { defaultValue: 'Fast' }) : t('t-run', { defaultValue: 'Run' })}
        </button>
        {flying ? (
          <button type="button" {...hold('down')}>
            {t('t-sink', { defaultValue: 'Sink' })}
          </button>
        ) : (
          <button type="button" {...hold('cut')}>
            {t('t-cut', { defaultValue: 'Cut' })}
          </button>
        )}
        <button type="button" {...hold('up')}>
          {flying ? t('t-climb', { defaultValue: 'Climb' }) : t('t-jump', { defaultValue: 'Jump' })}
        </button>
      </div>
    </>
  );
}
