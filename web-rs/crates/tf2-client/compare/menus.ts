/** The options and the variables behind them, the lists of keys and of advanced options, and the menus that files make. */
import {
  readSettingsCvar,
  settingsCvarDef,
  settingsCvarNames,
  writeSettingsCvar,
} from '@/lib/tf2-game/console/settings-cvars';
import { HELD_ACTIONS, IMPULSE_ACTIONS } from '@/lib/tf2-game/client/input/actions';
import { advancedGroups, parseUserScr, type ScrItem } from '@/lib/tf2-game/client/menus/advanced-options';
import {
  backgroundImage,
  buildGameMenu,
  CHAPTER_BACKGROUNDS_FILE,
  GAME_MENU_FILE,
  MAIN_MENU_FILE,
  menuCommand,
  parseChapterBackgrounds,
  parseCharacterBackgrounds,
  type MenuCommand,
  type MenuEntry,
} from '@/lib/tf2-game/client/menus/game-menu';
import { kbActFile, keyListRows, parseKbAct, rebindChecked } from '@/lib/tf2-game/client/menus/kb-act';
import { buildLoadoutPanel, CLASS_LOADOUT_FILE } from '@/lib/tf2-game/client/menus/loadout-layout';
import {
  ADVANCED_FALLBACK,
  advancedControl,
  controlRange,
  controlValue,
  hasOptionCvar,
  OPTIONS_TABS,
  setControl,
  tabControls,
} from '@/lib/tf2-game/client/menus/options';
import { menuFiles } from '@/lib/tf2-game/client/menus/source';
import {
  backgroundFor,
  emptyMenuChannel,
  gameUiStyle,
  menuText,
  parseChapterList,
  parseGameMenu,
  parseGameTitle,
} from '@/lib/tf2-game/client/menus/source-gameui';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, type Dice } from './dice';
import { base, block, holed, line, plain, reader, scheme, screen, some, type Files } from './files';
import { GAMES, some as kept, written } from './kept';

export const KEPT = 49;
let few = false;

const RAW = [
  '0',
  '1',
  '-1',
  '2',
  '100',
  '0.5',
  '-0.022',
  '3.7',
  '75',
  '1e3',
  '',
  ' 5 ',
  'abc',
  'on',
  'auto',
  '1920x1080',
  'white',
  'crosshair4',
  '"x"',
  'NaN',
  '1e999',
  '255',
];

function options(d: Dice): Case {
  const game = d.pick(GAMES);
  const { text, settings: stored } = kept(d, game);
  let settings = stored;
  const names = settingsCvarNames(game);
  const all = OPTIONS_TABS.flatMap((tab) => [tabControls(game, tab), tabControls(game, tab, true)]);
  const controls = all.flat();
  const acts: unknown[] = [];
  const got: unknown[] = [];
  const first = names.map((name) => readSettingsCvar(game, settings, name));
  for (let i = few ? 8 : 25; i > 0; i--) {
    let said: unknown;
    if (d.chance(0.5)) {
      const [name, raw] = [d.chance(0.97) ? d.pick(names) : 'nope', d.pick(RAW)];
      acts.push([name, raw]);
      settings = writeSettingsCvar(game, settings, name, raw) ?? settings;
      said = readSettingsCvar(game, settings, name);
    } else {
      const control = d.pick(controls);
      const value =
        control.kind === 'toggle'
          ? d.chance(0.5)
          : control.kind === 'slider'
            ? d.pick([0, 1, -0.5, 0.022, 63.25, 1e6])
            : control.kind === 'select'
              ? d.pick([...(control.choices ?? []).map((c) => c.value), 'x'])
              : false;
      acts.push([control.id, value, control.kind]);
      settings = setControl(game, settings, control, value);
      said = controlValue(game, settings, control);
    }
    got.push([said, written(game, settings)]);
  }
  return {
    ask: { options: acts, game, text },
    got: {
      names,
      normal: names.map((name) => settingsCvarDef(game, name)?.type),
      first,
      got,
      shown: all.map((page) =>
        page.map((c) => [
          c.id,
          controlValue(game, settings, c),
          ...Object.values(controlRange(game, c)),
          c.choices?.filter((o) => !o.games || o.games.includes(game)).map((o) => o.value) ?? [],
        ]),
      ),
      files: menuFiles(game),
    },
  };
}

function advanced(d: Dice): Case {
  const entry = () => {
    const kind = d.pick([
      'BOOL',
      'bool',
      'SLIDER 0 1',
      'SLIDER -1 -1',
      'NUMBER 3 x',
      'STRING',
      'LIST "#A" "0" "b" "1" "odd"',
      'LIST',
      'BUTTON',
      'CATEGORY',
      'WHAT',
      '',
    ]);
    const name = d.pick([
      'cl_autoreload',
      'hud_fastswitch',
      'viewmodel_fov',
      'category2',
      'sensitivity',
      'nope',
      'closecaption',
      'fov_desired',
      'é',
    ]);
    const words = d.pick(['"#TF_Prompt" "#Tip"', '"Prompt // no"', '"" "tip"', '']);
    return `"${name}" { ${words} { ${kind} } ${d.pick(['{ "0" }', '{ "" }', '{ }', '', '{ 0.75 }'])} }${d.pick(['\n', ' // why\n', ' stray '])}`;
  };
  let text = `VERSION 1.0\n${d.pick(['DESCRIPTION INFO_OPTIONS', 'description x', 'DESCRIPTION', ''])}\n{\n${Array.from({ length: d.upTo(14) }, entry).join('')}}`;
  if (d.chance(0.3)) text = holed(d, text);
  const game = d.pick(GAMES);
  const read = parseUserScr(text);
  const items = read.length ? read : ADVANCED_FALLBACK;
  const has = (cvar: string) => hasOptionCvar(game, cvar);
  const flat = ({ items: list, ...item }: ScrItem) => ({
    ...item,
    items: list?.map((one) => [one.label, one.value]),
  });
  const groups = advancedGroups(items, has);
  const controls = groups.flatMap((group) => group.items).map((item) => advancedControl(game, item));
  return {
    ask: { advanced: text, game },
    got: {
      items: items.map(flat),
      groups: groups.map((group) => ({
        title: group.title ?? null,
        items: group.items.map(flat),
      })),
      controls: controls.map((c) => [c.kind, c.step ?? null, c.format ?? null, c.key, controlRange(game, c).min]),
    },
  };
}

const COMMANDS = [
  '+forward',
  '+attack',
  ' +ATTACK2 ',
  '+score',
  'messagemode',
  'messagemode2',
  'voicemenu  0 0',
  'impulse 100',
  '+taunt',
  '+helpme',
  'phys_swap',
  'reload',
  '+reload',
  'medic',
  'flashlight',
  'slot1',
  'slot9',
  'lastinv',
  'invnext',
  '+duck',
  '+jump',
  'menu',
  'say',
  'nope',
  '',
  'changeclass',
  'toggleconsole',
  'save quick',
];
function keys(d: Dice): Case {
  const lines = Array.from({ length: d.upTo(16) }, () =>
    d.chance(0.25)
      ? `"blank" "${d.pick(['#Valve_Title', '=====', 'Words', ''])}"`
      : d.chance(0.05)
        ? '"x" { "a" "b" }'
        : `"${d.pick(COMMANDS)}" "${d.pick(['#Valve_Fwd', 'Fire', ' x '])}"`,
  );
  let text = lines.join('\n');
  if (d.chance(0.2)) text = holed(d, text);
  const game = d.pick(GAMES);
  const { text: settings, settings: had } = kept(d, game);
  const action = d.pick([...HELD_ACTIONS, ...IMPULSE_ACTIONS]);
  const code = d.pick([
    'Escape',
    'Backquote',
    'KeyW',
    'KeyA',
    'Mouse1',
    'KeyF',
    'Digit1',
    'ShiftLeft',
    'Space',
    'KeyE',
  ]);
  const bound = rebindChecked(had.keybinds, action, code);
  return {
    ask: { keys: text, game, text: few ? null : settings, action, code },
    got: {
      rows: keyListRows(game, d.chance(0) ? null : parseKbAct(text)),
      file: kbActFile(game),
      bound: few ? null : bound.ok ? [Object.entries(bound.keybinds), bound.displaced] : null,
    },
  };
}

const ENTRIES: MenuEntry[] = [
  ['find', '#MMenu_FindAGame', 'Find a game'],
  ['offline', undefined, 'Offline practice'],
  ['loadout', '#MMenu_CharacterSetup', 'Items', 'glyph_items'],
  ['options', undefined, 'Options', 'glyph_options'],
  ['advanced', '#GameUI_No', 'Advanced', 'glyph_steamworkshop'],
  ['console', undefined, 'Developer console'],
  ['hud', undefined, 'HUD "editor"', 'glyph_hud'],
  ['quit', '#GameUI_GameMenu_Quit', 'Quit'],
  ['resume', '#GameUI_GameMenu_ResumeGame', 'Resume'],
  ['server', undefined, '#Server'],
  ['team', undefined, 'Change team'],
  ['class', undefined, 'Change class'],
  ['disconnect', '#GameUI_GameMenu_Disconnect', 'Disconnect'],
].map(([command, token, text, image]) => ({
  command: command as MenuCommand,
  text: text!,
  ...(token ? { token } : {}),
  ...(image ? { image } : {}),
}));
const WORDS: Record<string, string> = {
  mmenu_findagame: 'Find a Game',
  gameui_gamemenu_quit: 'QUIT',
  gameui_gamemenu_resumegame: 'Resume game',
  own_label: 'Own é',
  mmenu_charactersetup: '',
};
const RAW_COMMANDS = [
  'engine  quit',
  'Quit',
  'find_game',
  'OpenOptionsDialog',
  'engine toggleconsole',
  'open_charinfo',
  'ResumeGame',
  'Disconnect',
  'openloadout',
  'engine disconnect',
  'OpenTF2Options',
  'nope',
  'quit prompt',
  'engine',
  'engine engine quit',
  '',
];

/** A list as the authors of HUDs write them. */
function list(d: Dice): string {
  const names = [
    'FindAGameButton',
    'CharacterSetupButton',
    'QuitButton',
    'SettingsButton',
    'TF2SettingsButton',
    'Mine"',
    'é',
    'StoreHasNewItemsImage',
    'ResumeGameButton',
    'NewServer',
    'Spacer',
  ];
  const item = () => {
    const inside = [
      ...some(
        d,
        [
          line(d, 'label', d.pick(['#OWN_label', '#nope', 'Plain', ''])),
          line(d, 'subimage', d.pick(['icon_x', ''])),
          line(d, 'OnlyInGame', d.pick(['0', '1'])),
          line(d, 'OnlyAtMenu', '1'),
        ],
        0.4,
      ),
    ];
    if (d.chance(0.85)) inside.push(line(d, 'command', d.pick(RAW_COMMANDS)));
    return block(d.pick(names).replace('"', ''), inside);
  };
  return block('GameMenu', Array.from({ length: d.upTo(9) }, item));
}
/** A screen of a few panels. */
function override(d: Dice): string {
  const place = () => [
    line(d, 'xpos', d.pick(['0', 'c-100', 'r50', '10'])),
    line(d, 'ypos', d.pick(['0', '30', 'c-10'])),
    line(d, 'wide', d.pick(['100', 'f0', '0'])),
    line(d, 'tall', d.pick(['30', '26', 'f0'])),
  ];
  const looks = () =>
    some(
      d,
      [
        line(d, 'defaultbgcolor_override', 'TanDark'),
        line(d, 'armedbgcolor_override', '46 43 42 255'),
        line(d, 'armedfgcolor_override', 'TanLight'),
        line(d, 'border_default', d.pick(['MainMenuButtonDefault', 'ButtonBorder', 'Nope'])),
        line(d, 'border_armed', 'MainMenuButtonArmed'),
        line(d, 'image_drawcolor', '235 226 202 255'),
        line(d, 'image_armedcolor', '255 255 255 255'),
        line(d, 'visible', d.pick(['0', '1'])),
        line(d, 'command', d.pick(RAW_COMMANDS)),
        line(d, 'labelText', d.pick(['#OWN_label', 'Go', '#x'])),
        line(d, 'font', 'HudFontSmallBold'),
      ],
      0.45,
    );
  const picture = () =>
    block('SubImage', [
      line(d, 'ControlName', 'ImagePanel'),
      line(d, 'image', d.pick(['glyph_options', 'x', ''])),
      line(d, 'wide', '20'),
      line(d, 'tall', '20'),
      line(d, 'xpos', '4'),
    ]);
  const wider = () =>
    d.chance(0.3) ? [block(d.pick(['if_wider', 'if_taller']), [line(d, 'xpos', '55'), line(d, 'wide', '77')])] : [];
  const button = (name: string) =>
    d.chance(0.5)
      ? block(name, [
          line(d, 'ControlName', 'CExImageButton'),
          ...place(),
          ...looks(),
          ...(d.chance(0.6) ? [picture()] : []),
          ...wider(),
        ])
      : block(name, [
          line(d, 'ControlName', 'EditablePanel'),
          ...place(),
          ...wider(),
          block('SubButton', [
            line(d, 'ControlName', 'CExImageButton'),
            ...place(),
            ...looks(),
            ...(d.chance(0.6) ? [picture()] : []),
            ...wider(),
          ]),
        ]);
  const frame = block('CTFMainMenuOverride', [
    line(d, 'ControlName', 'CHudMainMenuOverride'),
    line(d, 'wide', 'f0'),
    line(d, 'tall', 'f0'),
    ...some(d, [line(d, 'button_x_offset', '-280'), line(d, 'button_y', '110'), line(d, 'button_y_delta', '6')], 0.8),
    ...(d.chance(0.9) ? [button('button_kv')] : []),
  ]);
  const image = (name: string) =>
    block(name, [
      line(d, 'ControlName', 'ImagePanel'),
      line(d, 'wide', 'f0'),
      line(d, 'tall', '480'),
      line(d, 'image', '../old'),
      ...wider(),
    ]);
  const names = [
    'CharacterSetupButton',
    'QuitButton',
    'SettingsButton',
    'TF2SettingsButton',
    'FindAGameButton',
    'SteamWorkshopButton',
    'RankPanel',
    'Footer',
    'ResumeGameButton',
  ];
  return block('Resource/UI/MainMenuOverride.res', [
    frame,
    ...some(d, [image('Background'), image('TFCharacterImage')], 0.8),
    ...some(d, names, 0.4).map(button),
  ]);
}

function menu(d: Dice): Case {
  const files: Files = {};
  if (few || d.chance(0.6))
    files[MAIN_MENU_FILE] = d.chance(0.05) ? null : d.chance(0.1) ? holed(d, override(d)) : override(d);
  if (d.chance(0.7)) files[GAME_MENU_FILE] = d.chance(0.1) ? null : d.chance(0.1) ? holed(d, list(d)) : list(d);
  const entries = some(d, ENTRIES, 0.7);
  if (entries.length && d.chance(0.2)) entries.push({ ...entries[0]!, text: 'Again' });
  const names = [
    'CharacterSetupButton',
    'QuitButton',
    'SettingsButton',
    'RmhMenu_find',
    'rmhmenu_quit',
    'RmhMenu_options',
    'FindAGameButton',
  ];
  const missing = d.pick([null, true, false]);
  const ask = {
    menu: files,
    screen: screen(d),
    inGame: d.chance(0.4),
    entries,
    hover: d.pick([null, ...names]),
    background: d.pick([null, '../console/background_upward']),
    character: d.pick([null, '../console/characters/heavy', '']),
    compact: d.chance(0.15),
    missing,
    minmode: d.chance(0.2),
  };
  const source = {
    readText: reader(files),
    scheme,
    env: PC_ENV,
    minmode: ask.minmode,
    strings: new Map(Object.entries(WORDS)),
  };
  const has =
    missing === null
      ? {}
      : {
          hasImage: (path: string) => (path.length % 3 === 0 ? undefined : missing),
        };
  const made = buildGameMenu({
    source,
    screen: ask.screen,
    inGame: ask.inGame,
    entries,
    hover: ask.hover,
    background: ask.background,
    character: ask.character,
    compact: ask.compact,
    ...has,
  });
  const raw = d.pick(RAW_COMMANDS);
  const chapters = d.pick([
    block('chapters', ['"1" "background_a"', '"2" "a b"', '"3" "background_a"', '"4" "b2"', '"x" { }']),
    '"a" "b"',
    '{',
    '',
  ]);
  const characters = block('c', [
    block('heavy', ['"Image" "../console/characters/heavy"']),
    block('b', ['"image" "a b"']),
    '"image" "x"',
    block('d', ['"other" "x"']),
  ]);
  return {
    ask: { ...ask, words: WORDS, raw, chapters, characters },
    got: {
      made: made && {
        scene: plain(made.scene),
        targets: made.targets,
        tall: made.buttonTall,
      },
      raw: menuCommand(raw),
      chapters: parseChapterBackgrounds(chapters),
      characters: parseCharacterBackgrounds(characters),
      background: backgroundImage('background_upward', ask.screen),
    },
  };
}

function loadout(d: Dice): Case {
  const files: Files = {};
  const text = base(CLASS_LOADOUT_FILE)!;
  if (d.chance(0.1))
    files[CLASS_LOADOUT_FILE] = d.pick([null, 'x { }', '"a" { "b" { "ControlName" "Frame" "item_ypos" "9" } }']);
  else if (!few && d.chance(0.2)) files[CLASS_LOADOUT_FILE] = holed(d, text);
  const words: Record<string, string> = d.chance(0.5) ? { classbeingequipped: '%loadoutclass% !' } : {};
  const ask = {
    loadout: files,
    screen: screen(d),
    minmode: d.chance(0.3),
    words,
    cls: d.pick(['spy', 'engineer', 'heavy', 'x']),
    name: d.pick(['Spy', 'Heavy é']),
    slots: some(
      d,
      [
        'action',
        'primary',
        'secondary',
        'melee',
        'pda',
        'pda2',
        'building',
        'cosmetic1',
        'cosmetic3',
        'cosmetic2',
        'nope',
      ],
      0.7,
    ),
  };
  const source = {
    readText: reader(files),
    scheme,
    env: PC_ENV,
    minmode: ask.minmode,
    strings: new Map(Object.entries(words)),
  };
  const made = buildLoadoutPanel({
    source,
    screen: ask.screen,
    cls: ask.cls,
    className: ask.name,
    slots: ask.slots,
  });
  return {
    ask,
    got: made && {
      ...made,
      scene: plain(made.scene),
      slots: made.slots.map((one) => [one.slot, one.rect]),
    },
  };
}

function gameui(d: Dice): Case {
  const entry = () =>
    block(
      d.pick(['1', '2', 'x']),
      some(
        d,
        [
          line(d, 'label', d.pick(['#GameUI_NewGame', 'Quit', ''])),
          line(
            d,
            'command',
            d.pick([
              'ResumeGame',
              'OpenNewGameDialog',
              'openloadgamedialog',
              'OpenOptionsDialog',
              'Quit',
              'QuitNoConfirm',
              'engine x',
            ]),
          ),
          line(d, 'notsingle', d.pick(['0', '1'])),
          line(d, 'OnlyInGame', '1'),
          line(d, 'ConsoleOnly', d.pick(['', '1'])),
        ],
        0.7,
      ),
    );
  const maybe = (text: string) => (d.chance(0.12) ? holed(d, text) : text);
  const menu = maybe(block('GameMenu', Array.from({ length: d.upTo(8) }, entry)));
  const info = maybe(
    block(
      'GameInfo',
      some(d, ['"game" "x"', '"Title" "HALF-LIFE\'"', '"title" ""', '"title2" "é"', '"title" "PORTAL"'], 0.6),
    ),
  );
  const chapters = maybe(
    block(
      'chapters',
      some(d, ['"1" "background01"', '"2" "background02"', '"3" "a b"', '"2" "background03"', '"9" "nope"'], 0.6),
    ),
  );
  const colors = some(
    d,
    [
      '"White" "255 255 255 255"',
      '"OffWhite" "221 221 221 120"',
      '"MainMenu.TextColor" "9 9 9 9"',
      '"Border.Dark" "1 2"',
      '"SelectionBG" "OffWhite"',
    ],
    0.6,
  );
  const settings = some(
    d,
    [
      '"MainMenu.TextColor" "White"',
      '"MainMenu.ArmedTextColor" "200 200 0 255"',
      '"Frame.BgColor" "OffWhite"',
      '"FgColor" "1 2 3 4"',
      '"Label.TextColor" "Nope"',
      '"FrameTitleBar.TextColor" "White"',
      '"Button.BgColor" ""',
    ],
    0.6,
  );
  const font = (name: string) =>
    block(
      name,
      Array.from({ length: d.upTo(3) }, (_, i) =>
        block(String(i + 1), [
          '"name" "' + d.pick(['HalfLife2', 'Verdana', 'DIN Light']) + '"',
          '"tall" "' + d.pick(['34', '14', 'x']) + '"',
          '"weight" "700"',
          ...(d.chance(0.5) ? ['"yres" "' + d.pick(['480 599', '600 767', '1 10000']) + '"'] : []),
        ]),
      ),
    );
  const text = () =>
    maybe(
      block('Scheme', [
        block('Colors', colors),
        block('BaseSettings', settings),
        block('Fonts', some(d, ['ClientTitleFont', 'MenuLarge', 'Default'], 0.8).map(font)),
      ]),
    );
  const files = Object.fromEntries(
    some(d, ['resource/clientscheme.res', 'resource/sourcescheme.res'], 0.8).map((path) => [path, text()]),
  );
  if (d.chance(0.6)) files[CHAPTER_BACKGROUNDS_FILE] = chapters;
  const images = Object.fromEntries(
    some(
      d,
      [
        'console/background01',
        'console/background01_widescreen',
        'console/background02',
        'console/background03_widescreen',
        'console/background_x',
        'console/startup',
        'other/background04',
      ],
      0.7,
    ).map((path, i) => [path, `i${i}.webp`]),
  );
  const fonts = Object.fromEntries(
    some(d, ['resource/din-light.OTF', 'resource/halflife2.ttf', 'resource/none.ttf', 'x/Verdana.ttf'], 0.8).map(
      (path, i) => [path, `f${i}.woff2`],
    ),
  );
  const empty = emptyMenuChannel('hl2');
  const channel = {
    ...empty,
    files,
    index: { ...empty.index, images, fonts },
    tokens: new Map([['gameui_quit', 'Quit it']]),
  };
  const words = d.pick(['#GameUI_Quit', '#nope', 'Plain', '']);
  const [chapter, aspect] = [d.upTo(6) - 1, d.pick([1.3, 1.6, 1.78])];
  const style = gameUiStyle(channel);
  return {
    ask: {
      gameui: { files, images, fonts },
      menu,
      info,
      chapters,
      words,
      chapter,
      aspect,
    },
    got: {
      entries: parseGameMenu(menu),
      title: parseGameTitle(info),
      list: parseChapterList(chapters),
      background: backgroundFor(channel, chapter, aspect),
      words: menuText(channel, words, 'Else'),
      vars: Object.entries(style.vars),
      style,
    },
  };
}

export function* cases(count: number): Generator<Case> {
  few = count === KEPT;
  for (let i = 0; i < count; i++) {
    const d = dice(i * 6101 + 11);
    yield [menu, options, advanced, keys, loadout, menu, gameui][i % 7]!(d);
  }
}
