/** The lists of lib/tf2-game/client that Rust takes as data (`pnpm games:tables tf2-client`). */
import { VOICE_TOKENS } from '@/lib/tf2-game/client/hud-adapter';
import { killIconName } from '@/lib/tf2-game/client/kill-icons';
import {
  ADVANCED_FALLBACK,
  ADVANCED_LABELS,
  OPTION_CONTROLS,
  OPTIONS_FILES,
  OPTIONS_TABS,
  TAB_TOKENS,
} from '@/lib/tf2-game/client/menus/options';

/** The feed's icons by number: what the function says of each, for it keeps its tables to itself. */
const icons = (ask: (id: number) => object, most: number, but: readonly number[] = []) =>
  Array.from({ length: most }, (_, id) => ({
    id,
    icon: killIconName({
      weapon: '?',
      weaponDefIndex: -1,
      customKill: 0,
      damageType: 0,
      selfInflicted: false,
      ...ask(id),
    }),
  })).filter(({ id, icon }) => icon !== '?' && !but.includes(id));

export default {
  options: {
    tabs: OPTIONS_TABS.map((id) => ({ id, token: TAB_TOKENS[id] })),
    controls: OPTION_CONTROLS,
    advanced: ADVANCED_FALLBACK,
    labels: ADVANCED_LABELS,
    files: Object.values(OPTIONS_FILES),
  },
  feed: {
    items: icons((weaponDefIndex) => ({ weaponDefIndex }), 40000),
    // Without those that go by the weapon too, which are in the code.
    kills: icons((customKill) => ({ customKill }), 200, [1, 2, 17, 18, 19, 51]),
    voices: VOICE_TOKENS,
  },
};
