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
import { adAt, AD_SECONDS, buildMainMenu, type MenuNews } from '@/lib/tf2-game/client/flow/main-menu';
import {
  CHAPTER_BACKGROUNDS_FILE,
  CHARACTER_BACKGROUNDS_FILE,
  DEFAULT_BACKGROUND,
  parseChapterBackgrounds,
} from '@/lib/tf2-game/client/menus/game-menu';
import { buildMenuScreen, loadoutClass, menuStep, openMenu, type MenuScene, type MenuView } from '@/lib/tf2-game/client/flow/menu-screens';
import { TF_CLASSES, type CatalogItem, type TfClass } from '@/lib/tf2-loadout/catalog-types';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { motionStill } from '@/lib/core/motion-still';
import { useCatalog } from '@/lib/tf2-loadout/use-catalog';
import { ItemIcon } from '../loadout/ItemTile';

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
  onRequest,
  onCommand,
  onQuit,
}: {
  art: HudArt;
  flow: Flow;
  inGame: boolean;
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

  const build = useCallback<SceneScreenProps['build']>(
    (b) => buildMainMenu({ ...b, inGame, look, background, ad, news }) ?? EMPTY,
    [inGame, look, background, ad, news],
  );
  const catalog = useCatalog();
  const items = catalog.status === 'ready' ? catalog.index.catalog.items : null;
  const [view, setView] = useState<MenuView | null>(null);
  const [cls, setCls] = useState<TfClass | null>(null);
  const act = (a: FlowTarget['action']) => {
    if (a.kind !== 'command') return;
    const opened = openMenu(a.command);
    if (opened) {
      setView(opened);
      return;
    }
    if (a.command === 'motd_show') setOpen((v) => !v);
    else if (a.command === 'motd_hide') setOpen(false);
    else if (a.command === 'next' || a.command === 'prev') {
      setStill(true);
      setAd((n) => n + (a.command === 'next' ? 1 : -1));
    } else onCommand(a.command);
  };

  const featured = useMemo(() => {
    const name = adAt(art.source, ad)?.item;
    return name && items ? items.find((i) => i.n === name) : undefined;
  }, [art, ad, items]);
  const overlay = useCallback(
    ({ scene }: FlowScene) => {
      const at = scene.nodes.find((n) => n.shown && n.name.toLowerCase() === 'itemicon' && /modelpanel/i.test(n.control));
      return featured && at ? (
        <div style={{ left: at.rect.x, top: at.rect.y, width: at.rect.w, height: at.rect.h }}>
          <ItemIcon item={featured} />
        </div>
      ) : null;
    },
    [featured],
  );

  const screen = useCallback<SceneScreenProps['build']>(
    (b) => (view && buildMenuScreen({ ...b, view, items: items ?? NO_ITEMS, inGame })) || EMPTY,
    [view, items, inGame],
  );
  const inScreen = (a: FlowTarget['action']) => {
    if (a.kind !== 'command' || !view) return;
    if (view.kind === 'quit' && a.command === 'confirm') {
      setView(null);
      onQuit();
      return;
    }
    const picked = TF_CLASSES[loadoutClass(a.command)];
    if (picked) {
      setCls(picked);
      return;
    }
    const next = menuStep(view, a.command, items ?? NO_ITEMS);
    if (next === undefined) onCommand(a.command);
    else setView(next);
  };
  const leaveLoadout = (command: string) => {
    if (command === 'back' || command.startsWith('_tab')) setCls(null);
    if (command === '_tab 1') setView(menuStep({ kind: 'items' }, command, NO_ITEMS) ?? null);
  };
  const back = () => view && setView(menuStep(view, 'back', NO_ITEMS) ?? null);
  const icons = useCallback(
    (built: FlowScene) =>
      (built as Partial<MenuScene>).icons?.map(({ item, rect }, i) => (
        <div key={i} style={{ left: rect.x, top: rect.y, width: rect.w, height: rect.h }}>
          <ItemIcon item={item} />
        </div>
      )),
    [],
  );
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
    bug: t('live-screen-bug', { defaultValue: 'Bug reporter' }),
  };

  const busy = flow.state.panels.length > 0 || !!flow.state.found;
  return (
    <>
      <div className="absolute inset-0" inert={busy || !!view}>
        <SceneScreen
          art={art}
          build={build}
          onAction={act}
          title={t('live-menu', { defaultValue: 'Main menu' })}
          z={inGame ? 20 : 5}
          overlay={overlay}
          focusFirst={inGame}
        />
      </div>
      <div className="contents" inert={!!view}>
        <Dashboard art={art} flow={flow} inGame={inGame} onRequest={(r) => (r === 'quit' ? setView({ kind: 'quit' }) : onRequest(r))} />
      </div>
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
      ) : view ? (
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
            focusFirst
          />
        </div>
      ) : null}
    </>
  );
}

const NO_ITEMS: readonly CatalogItem[] = [];
const EMPTY: FlowScene = { scene: { screen: { w: 1, h: 1 }, nodes: [], images: [] }, targets: [] };
