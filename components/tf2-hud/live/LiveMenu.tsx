/**
 * TF2's main menu in the live mode, and the same menu behind Esc in a match, drawn from the HUD being edited
 * (lib/tf2-game/client/flow/main-menu.ts) with the matchmaking dashboard over it. Each button opens the
 * screen it opens in TF2.
 */

import { lazy, useCallback, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import Dashboard from '@/components/tf2-game/flow/Dashboard';
import SceneScreen, { type HudArt, type SceneScreenProps } from '@/components/tf2-game/flow/SceneScreen';
import type { Flow } from '@/components/tf2-game/flow/use-flow';
import type { FlowScene, FlowTarget } from '@/lib/tf2-game/client/flow/flow-scene';
import type { FlowRequest } from '@/lib/tf2-game/client/flow/flow-state';
import { menuLook } from '@/lib/tf2-game/client/flow/holiday';
import { adAt, AD_SECONDS, buildMainMenu, friendName, type MenuNews, type MenuPopup } from '@/lib/tf2-game/client/flow/main-menu';
import type { RankType } from '@/lib/tf2-game/client/flow/rank';
import {
  CHAPTER_BACKGROUNDS_FILE,
  CHARACTER_BACKGROUNDS_FILE,
  DEFAULT_BACKGROUND,
  parseChapterBackgrounds,
} from '@/lib/tf2-game/client/menus/game-menu';
import { buildMenuScreen, loadoutClass, menuStep, openMenu, STORE, type MenuScene, type MenuView } from '@/lib/tf2-game/client/flow/menu-screens';
import type { DialogPlayer } from '@/lib/tf2-game/client/flow/player-dialogs';
import { TF_CLASSES, type CatalogItem, type TfClass } from '@/lib/tf2-loadout/catalog-types';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { motionStill } from '@/lib/core/motion-still';
import { useCatalog } from '@/lib/tf2-loadout/use-catalog';
import { ItemIcon } from '../loadout/ItemTile';
import { say } from './say';

const LiveLoadout = lazy(() => import('./LiveLoadout'));

/** The menu picks its background and character once, as TF2 does when it starts. */
const dice = Array.from({ length: 4 }, () => Math.random());
const roller = () => {
  let i = 0;
  return (n: number) => Math.floor((dice[i++ % dice.length] ?? 0) * n);
};

export default function LiveMenu({
  art,
  flow,
  inGame,
  players,
  onRequest,
  onCommand,
  onQuit,
}: {
  art: HudArt;
  flow: Flow;
  inGame: boolean;
  players?: readonly DialogPlayer[];
  onRequest: (request: FlowRequest) => void;
  /** A button the menu does not answer itself (`plainCommand`). */
  onCommand: (command: string) => void;
  /** Yes, quit. */
  onQuit: () => void;
}) {
  const { t } = useTranslation('c-tf2-hud');
  const fmt = useLocaleFormat();
  const [now] = useState(() => new Date());
  const { readText } = art.source;
  const characters = readText(CHARACTER_BACKGROUNDS_FILE);
  const chapters = readText(CHAPTER_BACKGROUNDS_FILE);
  const look = useMemo(() => menuLook(characters, now, roller()), [characters, now]);
  const background = useMemo(() => {
    const list = parseChapterBackgrounds(chapters);
    return list[Math.floor((dice[3] ?? 0) * list.length)] ?? DEFAULT_BACKGROUND;
  }, [chapters]);

  const [ad, setAd] = useState(0);
  const [still, setStill] = useState(false);
  useEffect(() => {
    if (still || motionStill()) return undefined;
    const id = window.setTimeout(() => setAd((n) => n + 1), AD_SECONDS * 1000);
    return () => window.clearTimeout(id);
  }, [ad, still]);

  const [open, setOpen] = useState(false);
  const title = t('live-news-title', { defaultValue: 'Your news panel' });
  const body = t('live-news-body', {
    defaultValue: 'Team Fortress 2 shows its latest announcement here: a heading, a title, a date, a picture and this text. Long text scrolls.',
  });
  const news = useMemo<MenuNews | null>(
    () =>
      open
        ? {
            header: art.source.strings.get('mmenu_news') ?? 'News',
            title,
            date: fmt.date(now, { month: 'short', day: 'numeric' }),
            body,
          }
        : null,
    [open, art, title, body, now, fmt],
  );

  const [rank, setRank] = useState<RankType>('casual');
  const [popup, setPopup] = useState<MenuPopup | null>(null);
  const [medal, setMedal] = useState<{ name: string; at: number }>();
  const build = useCallback<SceneScreenProps['build']>(
    (b) => buildMainMenu({ ...b, inGame, look, background, ad, news, medal, rank, popup }) ?? EMPTY,
    [inGame, look, background, ad, news, medal, rank, popup],
  );
  const catalog = useCatalog();
  const items = catalog.status === 'ready' ? catalog.index.catalog.items : null;
  const [view, setView] = useState<MenuView | null>(null);
  const featured = useMemo(() => {
    const name = adAt(art.source, ad)?.item;
    return name && items ? items.find((i) => i.n === name) : undefined;
  }, [art, ad, items]);
  const { strings } = art.source;
  const act = (a: FlowTarget['action'], id: string) => {
    if (a.kind !== 'command') return;
    const from = popup;
    setPopup(null);
    const opened = openMenu(a.command);
    if (opened) {
      setView(opened);
      return;
    }
    const friend = /^open_menu (\d)$/.exec(a.command)?.[1];
    if (friend) setPopup(from?.at === id ? null : { kind: 'friend', at: id, friend: Number(friend) });
    else if (a.command === 'open_rank_type_menu') setPopup(from?.at === id ? null : { kind: 'rank', at: id });
    else if (a.command === 'view_match_rank_casual' || a.command === 'view_match_rank_comp')
      setRank(a.command === 'view_match_rank_comp' ? 'comp' : 'casual');
    else if (a.command.startsWith('context_') && from?.kind === 'friend') {
      const other = friendName(from.friend);
      const says = (token: string) => strings.get(token)?.replace(/\p{Cc}/gu, '').replace('%other%', other);
      const joining = says('tf_friends_joinrequest_outgoing');
      const inviting = says('tf_friends_inviterequest_outgoing');
      if (a.command === 'context_joinparty' && joining) say(joining);
      else if (a.command === 'context_inviteparty' && inviting) say(inviting);
      else say(t('live-friend-chat', { defaultValue: 'In TF2 this opens a Steam chat with {{name}}.', name: other }));
    } else if (a.command === 'purchase') setView({ ...STORE, checkout: !!featured, cart: featured ? [featured.id] : [] });
    else if (a.command === 'market') openPage(marketPage(adAt(art.source, ad)?.item ?? ''));
    else if (a.command === 'motd_show') setOpen((v) => !v);
    else if (a.command === 'motd_hide') setOpen(false);
    // One press in ten is a critical one.
    else if (a.command === 'medal_clicked') setMedal((m) => ({ name: Math.random() < 0.1 ? 'click_b' : 'click_a', at: (m?.at ?? 0) + 1 }));
    else if (a.command === 'next' || a.command === 'prev') {
      setStill(true);
      setAd((n) => n + (a.command === 'next' ? 1 : -1));
    } else onCommand(a.command);
  };

  const overlay = useCallback(
    ({ scene }: FlowScene) => {
      const at = scene.nodes.find((n) => n.shown && n.name.toLowerCase() === 'itemicon' && /modelpanel/i.test(n.control));
      return featured && at ? (
        <div className="tf2f-item" style={{ left: at.rect.x, top: at.rect.y, width: at.rect.w, height: at.rect.h }}>
          <ItemIcon item={featured} />
        </div>
      ) : null;
    },
    [featured],
  );

  const busy = flow.state.panels.length > 0 || !!flow.state.found;
  return (
    <>
      <div className="absolute inset-0" inert={busy || !!view}>
        <SceneScreen
          art={art}
          build={build}
          onAction={act}
          onBack={popup ? () => setPopup(null) : undefined}
          onOutside={() => setPopup(null)}
          title={t('live-menu', { defaultValue: 'Main menu' })}
          z={inGame ? 20 : 5}
          overlay={overlay}
          focusFirst={inGame}
        />
      </div>
      <div className="contents" inert={!!view}>
        <Dashboard art={art} flow={flow} inGame={inGame} onRequest={(r) => (r === 'quit' ? setView({ kind: 'quit' }) : onRequest(r))} />
      </div>
      {view ? (
        <MenuScreens art={art} inGame={inGame} players={players} view={view} onView={setView} onCommand={onCommand} onQuit={onQuit} />
      ) : null}
    </>
  );
}

/** The screens the menu's buttons open. Closing the last one is `onView(null)`. */
export function MenuScreens({
  art,
  inGame,
  players,
  view,
  onView,
  start = null,
  onLeaveLoadout,
  onCommand,
  onQuit,
}: {
  art: HudArt;
  inGame: boolean;
  players?: readonly DialogPlayer[];
  view: MenuView;
  onView: (view: MenuView | null) => void;
  /** Open on this class's loadout, over the class picker. */
  start?: TfClass | null;
  /** Back on that loadout, where it was opened on its own. */
  onLeaveLoadout?: () => void;
  onCommand: (command: string) => void;
  onQuit?: () => void;
}) {
  const { t } = useTranslation('c-tf2-hud');
  const catalog = useCatalog();
  const items = catalog.status === 'ready' ? catalog.index.catalog.items : null;
  const [cls, setCls] = useState<TfClass | null>(start);
  const screen = useCallback<SceneScreenProps['build']>(
    (b) => buildMenuScreen({ ...b, view, items: items ?? NO_ITEMS, inGame, players }) || EMPTY,
    [view, items, inGame, players],
  );
  const inScreen = (a: FlowTarget['action']) => {
    if (a.kind !== 'command') return;
    if (view.kind === 'quit' && a.command === 'confirm') {
      onView(null);
      onQuit?.();
      return;
    }
    const picked = TF_CLASSES[loadoutClass(a.command)];
    if (picked) {
      setCls(picked);
      return;
    }
    const next = menuStep(view, a.command, items ?? NO_ITEMS);
    if (next === undefined) onCommand(a.command);
    else onView(next);
    if (next === null && (a.command === 'report' || a.command === 'callvote'))
      say(t('live-told-nobody', { defaultValue: 'In TF2 this goes to the server. The live test tells nobody.' }));
  };
  const leaveLoadout = (command: string) => {
    if (command === 'back' && onLeaveLoadout) onLeaveLoadout();
    else if (command === 'back' || command.startsWith('_tab')) setCls(null);
    if (command === '_tab 1') onView(menuStep({ kind: 'items' }, command, NO_ITEMS) ?? null);
  };
  const back = () => onView(menuStep(view, 'back', NO_ITEMS) ?? null);
  const icons = useCallback(
    (built: FlowScene) =>
      (built as Partial<MenuScene>).icons?.map(({ item, rect }, i) => (
        <div key={i} className="tf2f-item" style={{ left: rect.x, top: rect.y, width: rect.w, height: rect.h }}>
          <ItemIcon item={item} />
        </div>
      )),
    [],
  );
  const words = 'search' in view ? (view.search ?? '') : '';
  const search = (built: FlowScene) => {
    const box = (built as Partial<MenuScene>).field;
    return box ? (
      <input
        type="search"
        className="tf2f-field"
        style={{ left: box.x, top: box.y, width: box.w, height: box.h, fontSize: Math.min(16, box.h * 0.7) }}
        aria-label={t('live-search', { defaultValue: 'Search items' })}
        value={words}
        // Before the screen takes back the focus of a button that has gone.
        onPointerDown={(e) => e.currentTarget.focus()}
        onChange={(e) => onView(menuStep(view, `_search ${e.target.value}`, items ?? NO_ITEMS) ?? view)}
      />
    ) : null;
  };
  const names: Record<MenuView['kind'], string> = {
    items: t('live-screen-items', { defaultValue: 'Items' }),
    stats: t('live-screen-stats', { defaultValue: 'Stats' }),
    backpack: t('live-screen-backpack', { defaultValue: 'Backpack' }),
    crafting: t('live-screen-crafting', { defaultValue: 'Crafting' }),
    armory: t('live-screen-catalog', { defaultValue: 'Mann Co. Catalog' }),
    trading: t('live-screen-trading', { defaultValue: 'Trading' }),
    store: t('live-screen-store', { defaultValue: 'Mann Co. Store' }),
    loadout: t('live-screen-loadout', { defaultValue: 'Loadout' }),
    quit: t('live-screen-quit', { defaultValue: 'Quit' }),
    contracts: t('live-screen-contracts', { defaultValue: 'Contracts' }),
    replays: t('live-screen-replays', { defaultValue: 'Replays' }),
    workshop: t('live-screen-workshop', { defaultValue: 'Steam Workshop' }),
    coach: t('live-screen-coach', { defaultValue: 'Coaching' }),
    achievements: t('live-screen-achievements', { defaultValue: 'Achievements' }),
    commentary: t('live-screen-commentary', { defaultValue: 'Developer commentary' }),
    mute: t('live-screen-mute', { defaultValue: 'Mute players' }),
    report: t('live-screen-report', { defaultValue: 'Report player' }),
    vote: t('live-screen-vote', { defaultValue: 'Vote setup' }),
    bug: t('live-screen-bug', { defaultValue: 'Bug reporter' }),
  };

  return (
    <>
      {cls && catalog.status === 'ready' ? (
        <div className="absolute inset-0" data-testid="live-screen-loadout">
          <ArrivalSuspense fallback={null}>
            <LiveLoadout
              art={art}
              idx={catalog.index}
              cls={cls}
              title={t('live-screen-loadout', { defaultValue: 'Loadout' })}
              inGame={inGame}
              onStep={leaveLoadout}
              icons={icons}
            />
          </ArrivalSuspense>
        </div>
      ) : cls ? null : (
        <div className="absolute inset-0" data-testid={`live-screen-${view.kind}`}>
          <SceneScreen
            key={view.kind}
            art={art}
            build={screen}
            onAction={inScreen}
            onBack={back}
            title={names[view.kind]}
            z={60}
            cover
            overlay={icons}
            field={search}
            onOutside={'drop' in view && view.drop ? back : undefined}
            focusFirst
          />
        </div>
      )}
    </>
  );
}

/** What TF2 opens on the web, in a tab of its own. */
export const openPage = (url: string) => window.open(url, '_blank', 'noopener,noreferrer');
const marketPage = (item: string) => `https://steamcommunity.com/market/listings/440/${encodeURIComponent(item)}`;

const NO_ITEMS: readonly CatalogItem[] = [];
const EMPTY: FlowScene = { scene: { screen: { w: 1, h: 1 }, nodes: [], images: [] }, targets: [] };
