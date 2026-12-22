/**
 * The HUD editor's live mode: the game itself (components/tf2-game), started from its main menu, with every
 * screen on the way drawn from the HUD being edited.
 *
 *   main menu → Find a Game → Casual, or Mann vs. Machine and its missions → a ten-second queue → match
 *   ready → loading → message of the day → the map's page → team → class → a test map with a friendly and an
 *   enemy bot → Esc menu → another queue, or back
 *
 * An edit is in the running game about a tenth of a second after it is made (use-live-hud.ts). "Pick a
 * panel" turns a press on the game into the place in the code, or a question to the assistant.
 *
 * No Mann vs. Machine is simulated: the match is the same two bots, and a scripted mission feeds its panels
 * (lib/tf2-game/client/mvm-test.ts).
 */

import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { useTranslation } from 'react-i18next';
import '@/lib/csgo-game/client/register-profile';
import '@/components/tf2-game/register-session';
import '@/components/tf2-game/tf2-game.css';
import { useSession } from '@/components/Providers';
import { useFlow } from '@/components/tf2-game/flow/use-flow';
import GameCanvas from '@/components/tf2-game/GameCanvas';
import type { LiveTest } from '@/components/tf2-game/GameHud';
import { useHudChoice } from '@/components/tf2-game/custom-hud/hud-choice';
import { defaultLayout } from '@/components/tf2-game/hud-layout';
import OptionsDialog from '@/components/tf2-game/menus/OptionsDialog';
import Tf2LoadingScreen from '@/components/tf2-game/menus/Tf2LoadingScreen';
import { useMenuSource } from '@/components/tf2-game/menus/use-menu-source';
import { HudProvider } from '@/components/tf2-game/use-hud';
import type { Picked } from '@/lib/tf2-game/client/custom-hud/drawn';
import type { HudArt } from '@/components/tf2-game/flow/SceneScreen';
import type { MenuView } from '@/lib/tf2-game/client/flow/menu-screens';
import type { TfClass } from '@/lib/tf2-loadout/catalog-types';
import type { FlowRequest } from '@/lib/tf2-game/client/flow/flow-state';
import type { HudMvmPhase } from '@/lib/tf2-game/client/hud-state';
import { createHudStore } from '@/lib/tf2-game/client/hud-store';
import { detectTouchFirst } from '@/lib/tf2-game/client/input/touch';
import { menuCommand, type MenuCommand } from '@/lib/tf2-game/client/menus/game-menu';
import { loadSettings, saveSettings, type GameSettings } from '@/lib/tf2-game/client/settings';
import { createTf2Client, type Tf2Client, type Tf2Session } from '@/lib/tf2-game/client/tf2-client';
import { findTf2LocalMap } from '@/lib/tf2-game/data/maps';
import type { HudTestKind } from '@/lib/tf2-game/server/match-host';
import { blockProps } from '@/lib/tf2-game/client/custom-hud/block-props';
import { toggleFullscreen } from '@/lib/shared/platform';
import { panelContext } from '@/lib/tf2-hud/ai-context';
import { propsFromMap } from '@/lib/tf2-hud/kv/props';
import { useTf2HudPrefs } from '@/lib/tf2-hud/prefs';
import { useEditor } from '@/lib/tf2-hud/store';
import { Modal } from '../ui';
import LiveBar from './LiveBar';
import { PaneNote, say } from './say';
import LiveMenu, { MenuScreens, openPage } from './LiveMenu';
import LiveStage, { type StageAspect } from './LiveStage';
import PickLayer from './PickLayer';
import { publishedTestMaps } from './test-map';
import { useLiveHud } from './use-live-hud';

const subscribeNoop = () => () => {};

/** The buttons that open a web page in TF2 (`CHudMainMenuOverride`, `CSteamWorkshopDialog`, `CStorePage`). */
const WEB_PAGES: Readonly<Record<string, string>> = {
  watch_stream: 'https://www.twitch.tv/directory/category/team-fortress-2',
  view_newuser_forums: 'https://steamcommunity.com/app/440/discussions/',
  marketplace: 'https://steamcommunity.com/market/search?appid=440',
  browse: 'https://steamcommunity.com/workshop/browse?appid=440',
  learn_more: 'https://www.teamfortress.com/contribute/',
  view_legal_agreement: 'https://steamcommunity.com/workshop/workshoplegalagreement/?appid=440',
};

interface Match {
  kind: HudTestKind;
  map: string;
  /** One client per match. */
  run: number;
}

export default function LiveGame({ onShowCode }: { onShowCode: () => void }) {
  const { t } = useTranslation('c-tf2-hud');
  const { ready, waiting } = useLiveHud();
  const art = useHudChoice((s) => (s.active?.hud.live ? s.active : null));
  const source = useMenuSource('tf2');
  const { data: auth } = useSession();
  const playerName = (auth as { user?: { name?: string | null } } | null)?.user?.name ?? null;

  const touch = useSyncExternalStore(subscribeNoop, detectTouchFirst, () => false);
  const [shape, setShape] = useState<StageAspect | null>(null);
  const aspect = shape ?? (touch ? 'fill' : '16:9');

  const [maps, setMaps] = useState<string[]>([]);
  useEffect(() => {
    let alive = true;
    void publishedTestMaps().then((m) => alive && setMaps(m));
    return () => {
      alive = false;
    };
  }, []);
  const map = useTf2HudPrefs((s) => s.liveMap);
  const setPref = useTf2HudPrefs((s) => s.set);

  /* ── the match ── */
  const [match, setMatch] = useState<Match | null>(null);
  const client = useRef<Tf2Client | null>(null);
  const [phase, setPhase] = useState<HudMvmPhase | null>(null);
  const phaseRef = useRef(phase);
  phaseRef.current = phase;
  const start = useCallback(
    async (kind: HudTestKind, on?: string) => {
      const have = maps.length ? maps : await publishedTestMaps();
      const chosen = on && have.includes(on) ? on : map && have.includes(map) ? map : have[0];
      if (!chosen) {
        say(t('live-no-map', { defaultValue: 'No test map could be loaded. Check your connection and try again.' }), 'error');
        return;
      }
      setPhase(null);
      setMatch((m) => ({ kind, map: chosen, run: (m?.run ?? 0) + 1 }));
    },
    [maps, map, t],
  );
  const flow = useFlow((kind) => void start(kind));
  const leave = useCallback(() => {
    client.current = null;
    setMatch(null);
  }, []);
  const holdPhase = (p: HudMvmPhase | null) => {
    setPhase(p);
    client.current?.holdMvmPhase(p);
  };

  /* ── the main menu ── */
  const [settings, setSettings] = useState<GameSettings>(() => loadSettings('tf2'));
  const onSettings = useCallback((next: GameSettings) => {
    setSettings(next);
    saveSettings('tf2', next);
  }, []);
  const [options, setOptions] = useState<'options' | 'advanced' | null>(null);
  const store = useMemo(() => createHudStore({ game: 'tf2' }), []);
  const hud = useMemo(
    () => ({ store, layout: defaultLayout('tf2'), screen: { w: 1280, h: 720 }, settings }),
    [store, settings],
  );
  const { send } = flow;
  const note = useCallback(
    (what: 'quit' | 'mode') =>
      say(
        what === 'quit'
          ? t('live-quit-note', { defaultValue: 'Quit closes the game in TF2. Switch to Design to leave the live game.' })
          : t('live-mode-note', { defaultValue: 'The live test plays Casual and Mann vs. Machine.' }),
      ),
    [t],
  );
  const onCommand = (c: string, inMatch?: (command: MenuCommand) => void) => {
    if (c === 'openoptionsdialog') (inMatch ?? setOptions)('options');
    else if (c === 'opentf2options') (inMatch ?? setOptions)('advanced');
    else if (WEB_PAGES[c]) openPage(WEB_PAGES[c]);
    // The Workshop's Load Test Map: `map itemtest`.
    else if (c === 'itemtest') void start('casual', 'itemtest');
    else if (menuCommand(c) === 'find') send({ kind: 'find' });
    else say(t('live-command-note', { defaultValue: 'In TF2 this button runs “{{command}}”. The live test has no screen for it.', command: c }));
  };
  const onRequest = (r: FlowRequest) => {
    if (r === 'quit') note('quit');
    else if (r === 'unavailable') note('mode');
  };

  /* ── picking a panel ── */
  const [picking, setPicking] = useState(false);
  const [picked, setPicked] = useState<Picked['node'] | null>(null);
  const showCode = (node: Picked['node']) => {
    useEditor.getState().jump(node.file, node.source.start);
    onShowCode();
  };
  const ask = () => {
    if (!picked || !art) return;
    const name = picked.keyPath[picked.keyPath.length - 1] ?? picked.name;
    const text = art.source.readText(picked.file);
    useEditor.getState().askAssistant({
      context: panelContext({
        panel: picked,
        props: (text && blockProps(text, art.source, name)) || propsFromMap({}),
        scheme: art.source.scheme,
      }),
    });
  };

  /* ── what the bar says ── */
  const { queue, found } = flow.state;
  const title = match ? (findTf2LocalMap(match.map)?.title ?? match.map) : '';
  const status = !ready
    ? t('live-status-loading', { defaultValue: 'Loading your HUD…' })
    : queue
      ? t('live-status-queue', { defaultValue: 'In the queue: a match comes up after 10 seconds.' })
      : found
        ? t('live-status-found', { defaultValue: 'A match is ready.' })
        : match
          ? match.kind === 'mvm'
            ? t('live-status-mvm', { defaultValue: 'Mann vs. Machine test on {{map}}: a scripted mission, one friendly bot, one enemy bot.', map: title })
            : t('live-status-match', { defaultValue: 'HUD test on {{map}}: one friendly bot, one enemy bot.', map: title })
          : t('live-status-menu', { defaultValue: 'Main menu. Find a Game starts a test match.' });

  const root = useRef<HTMLDivElement>(null);
  const canFullscreen = useSyncExternalStore(subscribeNoop, () => !!document.fullscreenEnabled, () => false);

  const session = useMemo<Tf2Session | null>(
    () =>
      match && {
        kind: 'offline',
        map: match.map,
        botCount: 0,
        difficulty: 'easy',
        maxPlayers: 24,
        playerName: playerName ?? t('live-player', { defaultValue: 'Player' }),
        hudTest: match.kind,
      },
    // eslint-disable-next-line react-hooks/exhaustive-deps -- one session per match
    [match],
  );
  const live: LiveTest | null = match && {
    kind: match.kind,
    map: {
      name: match.map,
      title,
      mode: match.kind === 'mvm' ? 'mvm' : match.map === 'itemtest' ? null : (findTf2LocalMap(match.map)?.mode ?? null),
    },
    escLayer: (api) =>
      art ? (
        <LiveMenu
          art={art}
          flow={flow}
          inGame
          players={api.players}
          onCommand={(c) => onCommand(c, api.command)}
          onQuit={() => note('quit')}
          onRequest={(r) => {
            if (r === 'resume') api.resume();
            else if (r === 'disconnect') api.disconnect();
            else onRequest(r);
          }}
        />
      ) : null,
    loadoutLayer: (cls, close) => (art ? <ClassLoadout art={art} cls={cls} onClose={close} onCommand={onCommand} /> : null),
  };

  return (
    <div ref={root} className="tf2hud-theme flex h-full min-h-0 flex-col bg-app-bg text-app-text" data-testid="live-game">
      <LiveBar
        status={status}
        waiting={waiting}
        onSkip={queue || (found && !found.joining) ? () => send({ kind: 'join' }) : undefined}
        onLeave={match ? leave : undefined}
        maps={maps}
        map={map}
        onMap={(m) => setPref('liveMap', m)}
        aspect={aspect}
        onAspect={setShape}
        phase={match?.kind === 'mvm' ? phase : undefined}
        onPhase={holdPhase}
        picking={picking}
        onPick={() => setPicking((v) => !v)}
        picked={picked?.name ?? null}
        onCode={() => picked && showCode(picked)}
        onAsk={ask}
        onFullscreen={canFullscreen ? () => root.current && void toggleFullscreen(root.current) : undefined}
      />
      <LiveStage aspect={aspect}>
        <PaneNote />
        {session && match && live ? (
          <GameCanvas
            key={match.run}
            game="tf2"
            sessionId="rmh-tf2-hud"
            title={title}
            live={live}
            create={(mount) => {
              const c = createTf2Client({ ...mount, session });
              client.current = c;
              if (match.kind === 'mvm' && phaseRef.current) c.holdMvmPhase(phaseRef.current);
              return c;
            }}
            onExit={leave}
            loadingScreen={(view) => <Tf2LoadingScreen view={view} map={match.map} mvm={match.kind === 'mvm'} />}
          />
        ) : ready && art ? (
          <HudProvider value={hud}>
            <LiveMenu art={art} flow={flow} inGame={false} onRequest={onRequest} onCommand={onCommand} onQuit={() => note('quit')} />
          </HudProvider>
        ) : (
          <p role="status" className="flex h-full items-center justify-center text-sm text-app-text-muted">
            {t('live-status-loading', { defaultValue: 'Loading your HUD…' })}
          </p>
        )}
        {picking ? (
          <PickLayer
            onCancel={() => setPicking(false)}
            onPick={(p) => {
              setPicking(false);
              setPicked(p.node);
              showCode(p.node);
            }}
          />
        ) : null}
      </LiveStage>
      <HudProvider value={hud}>
        <Modal
          open={options !== null}
          onOpenChange={(o) => !o && setOptions(null)}
          title={t('live-options', { defaultValue: 'Options' })}
          wide
        >
          <OptionsDialog
            game="tf2"
            settings={settings}
            onChange={onSettings}
            source={source}
            accountName={playerName}
            initialTab={options === 'advanced' ? 'multiplayer' : 'keyboard'}
            initialAdvanced={options === 'advanced'}
          />
        </Modal>
      </HudProvider>
    </div>
  );
}

/** A class's loadout opened from the class menu: Back goes there, the tabs to the rest of the items. */
function ClassLoadout({
  art,
  cls,
  onClose,
  onCommand,
}: {
  art: HudArt;
  cls: TfClass;
  onClose: () => void;
  onCommand: (command: string) => void;
}) {
  const [view, setView] = useState<MenuView>({ kind: 'items' });
  return (
    <MenuScreens
      art={art}
      inGame
      view={view}
      onView={(next) => (next ? setView(next) : onClose())}
      start={cls}
      onLeaveLoadout={onClose}
      onCommand={onCommand}
    />
  );
}
