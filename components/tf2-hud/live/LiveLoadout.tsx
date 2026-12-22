/**
 * TF2's class loadout screen in the live mode (`CClassLoadoutPanel`, classloadoutpanel.res), drawn from the
 * HUD being edited like the menus around it, with the class in 3D and the items' icons laid over it. A slot
 * opens the loadout builder's item picker; what is chosen is this device's own loadout, worn from the
 * next match or, in one, the next respawn.
 */

import { useCallback, useState } from 'react';
import SceneScreen, { type HudArt, type SceneScreenProps } from '@/components/tf2-game/flow/SceneScreen';
import { useHudContext, useHudState } from '@/components/tf2-game/use-hud';
import { loadoutPlayer } from '@/lib/tf2-game/client/custom-hud/class-player';
import { useLoadoutEditor } from '@/components/tf2-game/menus/use-loadout-editor';
import type { FlowScene, FlowTarget } from '@/lib/tf2-game/client/flow/flow-scene';
import { buildMenuScreen, type MenuView } from '@/lib/tf2-game/client/flow/menu-screens';
import { COSMETIC_KEYS, TAUNT_KEYS, TF_CLASSES, type TfClass } from '@/lib/tf2-loadout/catalog-types';
import { presetOn, switchPreset } from '@/lib/tf2-loadout/local-drafts';
import { stockLoadout } from '@/lib/tf2-loadout/rules';
import type { CatalogIndex } from '@/lib/tf2-loadout/use-catalog';
import { Picker } from '../loadout/Tf2LoadoutBuilder';
import PlayerViewer from '../loadout/PlayerViewer';
import { Modal } from '../ui';

const EMPTY: FlowScene = { scene: { screen: { w: 1, h: 1 }, nodes: [], images: [] }, targets: [] };

export default function LiveLoadout({
  art,
  idx,
  cls,
  title,
  inGame,
  onStep,
  icons,
}: {
  art: HudArt;
  idx: CatalogIndex;
  cls: TfClass;
  title: string;
  /** In a match, what was changed goes to it on the way out, as in TF2. */
  inGame: boolean;
  /** A button that leaves this screen (Back, the tabs). */
  onStep: (command: string) => void;
  icons: (built: FlowScene) => React.ReactNode;
}) {
  const { store } = useHudContext();
  const state = useHudState();
  const ed = useLoadoutEditor(idx, inGame ? { store, state } : null, cls);
  const [before] = useState(ed.slots);
  const leave = (command: string) => {
    if (inGame && ed.slots !== before) ed.equip();
    onStep(command);
  };
  const [taunts, setTaunts] = useState(false);
  const { slots, weaponKeys, slotLabel, heldSlot, worn } = ed;
  const team = state.local?.team === 3 ? 3 : 2;
  const [preset, setPreset] = useState(() => presetOn(cls));
  const [turn, setTurn] = useState(0);
  // The panel's painter has no particles, so a player with an unusual effect on is drawn by the builder's viewer.
  const glows = worn.some((w) => w.effect);
  const build = useCallback<SceneScreenProps['build']>(
    (b) => {
      const view: MenuView = { kind: 'loadout', cls: TF_CLASSES.indexOf(cls), taunts };
      const items = [...weaponKeys, ...COSMETIC_KEYS, 'action', ...TAUNT_KEYS].map((key) => {
        const entry = slots[key];
        const item = entry ? idx.item(entry.item) : undefined;
        return { key, label: slotLabel(key), item, quality: item?.q };
      });
      const built = buildMenuScreen({ ...b, view, items: idx.catalog.items, inGame: false, worn: items, preset });
      if (!built) return EMPTY;
      return glows ? built : { ...built, shows: { classmodelpanel: { player: loadoutPlayer(cls, team, idx.catalog, slots, heldSlot ?? 'primary'), turn } } };
    },
    // `slotLabel` is made anew each time; it changes with the class and the language, which remount this.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [cls, taunts, idx, slots, weaponKeys, heldSlot, glows, team, turn, preset],
  );
  const act = (a: FlowTarget['action']) => {
    if (a.kind !== 'command') return;
    const slot = /^_slot (\w+)$/.exec(a.command)?.[1];
    if (slot) ed.selectSlot(slot);
    else if (a.command === 'tauntloadout' || a.command === 'characterloadout') setTaunts(a.command === 'tauntloadout');
    else if (a.command.startsWith('_preset ')) {
      const to = Number(a.command.slice('_preset '.length));
      ed.edit(switchPreset(cls, to, slots) ?? stockLoadout(idx.catalog, cls));
      setPreset(to);
    } else leave(a.command);
  };
  // `CBaseModelPanel::OnCursorMoved`: a degree a pixel, at TF2's own size of the panel.
  const grab = (e: React.PointerEvent) => e.currentTarget.setPointerCapture(e.pointerId);
  const drag = (e: React.PointerEvent) => {
    if (e.currentTarget.hasPointerCapture(e.pointerId)) setTurn((n) => (n + e.movementX) % 360);
  };
  const overlay = useCallback(
    (built: FlowScene) => {
      const at = built.scene.nodes.find((n) => n.name.toLowerCase() === 'classmodelpanel' && n.shown)?.rect;
      return (
        <>
          {at ? (
            <div style={{ left: at.x, top: at.y, width: at.w, height: at.h }}>
              {glows ? (
                <PlayerViewer cls={cls} worn={worn} team={team === 3 ? 'blu' : 'red'} bare className="size-full" />
              ) : (
                <div className="pointer-events-auto size-full cursor-grab touch-pan-y active:cursor-grabbing" onPointerDown={grab} onPointerMove={drag} />
              )}
            </div>
          ) : null}
          {icons(built)}
        </>
      );
    },
    [cls, worn, icons, team, glows],
  );
  return (
    <>
      <SceneScreen art={art} build={build} onAction={act} onBack={() => leave('back')} title={title} z={60} cover overlay={overlay} focusFirst />
      <Modal open={ed.selected !== null} onOpenChange={(o) => !o && ed.setSelected(null)} title={ed.selected ? ed.slotLabel(ed.selected) : ''} wide>
        {ed.selected ? (
          <Picker
            key={ed.selected}
            idx={idx}
            cls={cls}
            slotKey={ed.selected}
            label={ed.slotLabel(ed.selected)}
            entry={ed.slots[ed.selected]}
            slots={ed.slots}
            onEquip={(item) => ed.equipItem(ed.selected!, item)}
            onPatch={(change) => ed.patch(ed.selected!, change)}
            onClear={() => ed.clear(ed.selected!)}
            onClose={() => ed.setSelected(null)}
            embedded
          />
        ) : null}
      </Modal>
    </>
  );
}
