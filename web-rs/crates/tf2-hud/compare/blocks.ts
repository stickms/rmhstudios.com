/** Blocks over real panel files: found, made, written into the panels, and the panels moved. */
import * as actions from "@/lib/tf2-hud/blocks/actions";
import {
  applyBlock,
  driftOf,
  keyState,
  memberValue,
  orphansOf,
  seedShared,
  type TextReader,
} from "@/lib/tf2-hud/blocks/apply";
import {
  align,
  applyWrites,
  boundsOf,
  distribute,
  moveBy,
  planWrites,
  stack,
  type AlignMode,
  type Delta,
} from "@/lib/tf2-hud/blocks/arrange";
import { parseBlocksDoc, serializeBlocksDoc } from "@/lib/tf2-hud/blocks/doc";
import { BLOCK_PRESETS, presetById } from "@/lib/tf2-hud/blocks/presets";
import {
  globToRegExp,
  listPanels,
  resolveRule,
  ruleFiles,
} from "@/lib/tf2-hud/blocks/rule";
import { suggestSimilar } from "@/lib/tf2-hud/blocks/suggest";
import {
  BLOCKS_FILE,
  SHARABLE_KEYS,
  type Block,
  type BlockMember,
  type BlockRule,
} from "@/lib/tf2-hud/blocks/types";
import { writePanelProp } from "@/lib/tf2-hud/panel-edit";
import { useTf2HudPrefs } from "@/lib/tf2-hud/prefs";
import { textContent } from "@/lib/tf2-hud/project/model";
import { buildScene } from "@/lib/tf2-hud/scene/build";
import type { Scene } from "@/lib/tf2-hud/scene/types";
import { COND_ENVS, type CondEnvName } from "@/lib/tf2-hud/scheme/cond";
import { parseScheme } from "@/lib/tf2-hud/scheme/scheme";
import { baseCache, useEditor } from "@/lib/tf2-hud/store";
import type { Case } from "../../../../scripts/web-rs/compare";
import { PANELS, base, dice } from "./base";

export const KEPT = 52;
type Dice = ReturnType<typeof dice>;
const ENVS = Object.keys(COND_ENVS) as CondEnvName[];
const UI = PANELS.filter((path) => path.startsWith("resource/ui/"));
const METERS = [
  "resource/ui/hudmediccharge.res",
  "resource/ui/huddemomancharge.res",
  "resource/ui/hudbowcharge.res",
  "resource/ui/huditemeffectmeter.res",
  "resource/ui/huditemeffectmeter_pyro.res",
  "resource/ui/hudplayerhealth.res",
  "resource/ui/hudammoweapons.res",
].filter((p) => base(p));
const VALUES = [
  "1",
  "100",
  " 60 ",
  "Red",
  '"TanLight"',
  "255 0 0 255",
  "",
  "a b",
  "0",
  "é",
];
const MADE = "resource/ui/made.res";
const seldom = (d: Dice, p: number) => d.next() < p;

/** A panel file as no author would write it: pins that go in circles, names that come twice, keys for each platform. */
function made(d: Dice, small: boolean): string {
  const names = ["One", "Two", "three", "Four", "FIVE", "one", "Six"];
  const cond = () =>
    seldom(d, 0.15) ? d.pick([" [$X360]", " [$WIN32]", " [!$WIN32]"]) : "";
  const number = (of: string[]) => d.pick(of) + d.upTo(60);
  const panel = (name: string, deep: number): string => {
    const x = d.upTo(3) * 12;
    const keys = [
      `"ControlName" "${d.pick(["CExLabel", "CExLabel", "CExLabel", "ImagePanel", "ContinuousProgressBar", "CExButton", "EditablePanel", "Mystery"])}"`,
      `"xpos" "${seldom(d, 0.6) ? x : number(["r", "c-", "c", "", "cs-0.5+"])}"${cond()}`,
      `"ypos" "${number(["", "", "r", "c"])}"${cond()}`,
      `wide ${d.pick(["20", "20", "40", "f0"])}`,
      `tall 10${cond()}`,
      `"fgcolor" "${d.pick(["Red", "Red", "Red", "Blue"])}"`,
    ];
    if (seldom(d, 0.3))
      keys.push(
        `"wide_minmode" "${d.upTo(30)}"`,
        `"xpos_minmode" "r${d.upTo(30)}"`,
      );
    if (seldom(d, 0.35)) keys.push(`"pin_to_sibling" "${d.pick(names)}"`);
    if (seldom(d, 0.2)) keys.push(`"visible" "${d.pick(["0", "1"])}"`);
    if (deep < 2 && seldom(d, 0.3))
      keys.push(panel(d.pick(names), deep + 1), panel(d.pick(names), deep + 1));
    return `"${name}"${cond()}\n{\n${keys.join("\n")}\n}`;
  };
  return `"Resource/UI/Made.res"\n{\n${Array.from({ length: small ? 3 : 3 + d.upTo(7) }, () => panel(d.pick(names), small ? 2 : 0)).join("\n")}\n}\n`;
}

/** The files of a question: some of the base's, and one that was made. */
function files(d: Dice, small: boolean) {
  const own = seldom(d, 0.5) ? { [MADE]: made(d, small) } : {};
  const of = small ? UI.filter((p) => base(p)!.length < 5000) : UI;
  const names = [
    ...new Set([
      ...Object.keys(own),
      d.pick(of),
      d.pick(seldom(d, 0.5) ? METERS : of),
    ]),
  ];
  const read = (p: string) =>
    (own as Record<string, string>)[p] ??
    (names.includes(p) ? base(p) : undefined);
  return { own, names, read, io: { read } as TextReader };
}

const plain = (m: BlockMember) => [m.file, m.path, m.pinned];
const drifts = (all: ReturnType<typeof driftOf>) =>
  all.map((x) => [plain(x.member), x.key, x.expected, x.actual ?? null]);

function members(
  d: Dice,
  f: ReturnType<typeof files>,
  env: CondEnvName,
): BlockMember[] {
  const all = f.names.flatMap((name) =>
    listPanels(f.read(name)!, name, COND_ENVS[env]),
  );
  const own = Array.from({ length: all.length ? 1 + d.upTo(6) : 0 }, () =>
    d.pick(all),
  ).map((p) => ({
    file: p.file,
    path: seldom(d, 0.1) ? p.path.map((key) => key.toUpperCase()) : p.path,
    pinned: seldom(d, 0.2) ? [d.pick(SHARABLE_KEYS).toUpperCase(), "wide"] : [],
  }));
  if (seldom(d, 0.15))
    own.push({
      file: d.pick([...f.names, "none.res"]),
      path: ["a", "gone"],
      pinned: [],
    });
  return own;
}

const shared = (d: Dice) =>
  Object.fromEntries(
    Array.from({ length: d.upTo(5) }, () => [
      d.pick(seldom(d, 0.5) ? ["wide", "tall", "fgcolor"] : SHARABLE_KEYS),
      d.pick(VALUES),
    ]),
  );

function written(d: Dice, small: boolean): Case {
  const f = files(d, small);
  const env = d.pick(ENVS);
  const opts = { env: COND_ENVS[env], minmode: seldom(d, 0.4) };
  const block: Block = {
    id: "b",
    name: "B",
    members: members(d, f, env),
    shared: shared(d),
  };
  const only = seldom(d, 0.3)
    ? [d.pick(["wide", "tall", "fgcolor"])]
    : undefined;
  const got = applyBlock(block, f.io, opts, only);
  const after = { read: (p: string) => got[p] ?? f.read(p) };
  const seeded = seedShared(block.members, f.io, opts);
  return {
    ask: {
      apply: block,
      shared: Object.entries(block.shared),
      own: f.own,
      names: f.names,
      env,
      minmode: opts.minmode,
      only: only ?? null,
    },
    got: {
      files: Object.entries(got),
      drift: drifts(driftOf(block, f.io, opts)),
      after: drifts(driftOf(block, after, opts)),
      lost: orphansOf(block, f.io, opts).map(plain),
      stands: block.members.map((m) =>
        Object.keys(block.shared).map((key) => [
          keyState(block, m, key, f.io, opts),
          memberValue(f.io, m, key, opts) ?? null,
        ]),
      ),
      shared: Object.entries(seeded.shared),
      mixed: seeded.mixed,
    },
  };
}

function found(d: Dice, small: boolean): Case {
  const f = files(d, small);
  const env = d.pick(ENVS);
  const globs = [
    "*",
    "resource/*/hud*.res",
    "RESOURCE/ui/*",
    "resource/ui/*e*r*.res",
    "resource/ui/hud(.res",
    "**",
    "*.res",
    "resource/*",
    "resource/ui/hudÉ*.res",
    "*/*/*",
    "resource/ui/*/x*",
    "resource/ui/made.res*",
    ...METERS,
  ];
  const rule: BlockRule = {
    files: Array.from({ length: 1 + d.upTo(2) }, () => d.pick(globs)),
    ...(seldom(d, 0.5)
      ? {
          controls: [
            d.pick([
              "cexlabel",
              "CTFImagePanel",
              "imagepanel",
              "EditablePanel",
            ]),
          ],
        }
      : {}),
    ...(seldom(d, 0.5)
      ? { name: d.pick(["label", "^c", "BG$", "(", "", "o", "^one$"]) }
      : {}),
  };
  const preset = d.pick(BLOCK_PRESETS);
  const names = [
    ...f.names,
    "resource/ui/hudé1.res",
    "resource/ui/sub/x.res",
    "resource/ui/HUDÉ.RES",
    "a\nb.res",
    ...PANELS.filter(() => seldom(d, small ? 0.004 : 0.02)),
  ];
  const all = [...METERS, MADE];
  const io = (p: string) => (METERS.includes(p) ? base(p) : f.read(p));
  return {
    ask: {
      rule,
      preset: preset.id,
      own: f.own,
      names: f.names,
      paths: names,
      all,
      env,
    },
    got: [
      f.names.map((name) =>
        listPanels(f.read(name)!, name, COND_ENVS[env]).map((p) => [
          p.path,
          p.name,
          p.control,
        ]),
      ),
      ruleFiles(rule, names),
      rule.files.map((g) => names.map((p) => globToRegExp(g).test(p))),
      resolveRule(rule, names, f.read, COND_ENVS[env]).map(plain),
      resolveRule(preset.rule, all, io, COND_ENVS[env]).map(plain),
      [preset.name, preset.description],
    ],
  };
}

function doc(d: Dice): Case {
  const some = (): unknown =>
    d.pick<unknown>([
      "a",
      "wide",
      1,
      null,
      true,
      [],
      ["a", 2, "b"],
      {},
      '\t"é\u{1F600}\u2028\u0001',
    ]);
  const maybe = (value: unknown) => (seldom(d, 0.15) ? some() : value);
  const one = () => ({
    id: maybe(d.pick(["a", "b", "c"])),
    name: maybe('N "é"\t'),
    members: maybe(
      Array.from({ length: d.upTo(3) }, () =>
        maybe({
          file: maybe("f.res"),
          path: maybe(["a", "b"]),
          ...(seldom(d, 0.7) ? { pinned: maybe(["wide"]) } : {}),
        }),
      ),
    ),
    shared: maybe({
      wide: maybe("1"),
      WIDE: "2",
      xpos: "3",
      [d.pick(SHARABLE_KEYS)]: maybe("4"),
    }),
    ...(seldom(d, 0.3)
      ? {
          rule: maybe({
            files: maybe(["*"]),
            controls: maybe(["label"]),
            name: maybe("x"),
          }),
        }
      : {}),
    ...(seldom(d, 0.3) ? { preset: maybe("meter-bars") } : {}),
    more: some(),
  });
  let text = JSON.stringify(
    maybe({
      version: some(),
      blocks: maybe(Array.from({ length: d.upTo(4) }, one)),
    }),
    null,
    d.upTo(3),
  );
  if (seldom(d, 0.4)) {
    const at = d.upTo(text.length + 1);
    text =
      text.slice(0, at) +
      d.pick([
        "",
        ",",
        '"',
        "\\",
        "{",
        "]",
        "0",
        "\n",
        "\u00a0",
        '"wide":"9",',
        "\\u00e9",
      ]) +
      text.slice(at + d.upTo(3));
  }
  // Half a letter cannot be asked about.
  text = text.replace(/\\ud[89a-f]../g, "").toWellFormed();
  return { ask: { doc: text }, got: serializeBlocksDoc(parseBlocksDoc(text)) };
}

const SCHEME = parseScheme('"Scheme"{"Colors"{}}', COND_ENVS.windows);
function scene(
  d: Dice,
  f: ReturnType<typeof files>,
  env: CondEnvName,
  minmode: boolean,
  small: boolean,
): Scene {
  const built = buildScene(
    {
      readText: f.read,
      scheme: SCHEME,
      env: COND_ENVS[env],
      screen: d.pick([
        { w: 640, h: 480 },
        { w: 1920, h: 1080 },
        { w: 1280, h: 720 },
      ]),
      minmode,
      showHidden: true,
      forceShown: new Set(),
      forceHidden: new Set(),
      vars: new Map(),
      strings: new Map(),
      progress: 0.5,
    },
    f.names,
  );
  // A panel's name is long and stands in many places, and nothing is read out of it.
  const ids = new Map(built.nodes.map((n, at) => [n.id, `p${at}`]));
  const nodes = built.nodes.map((n) => ({ ...n, id: ids.get(n.id)!, parentId: n.parentId && ids.get(n.parentId)! }));
  return { ...built, nodes: small ? nodes.slice(0, 8) : nodes };
}
const asked = (s: Scene) => ({
  screen: s.screen,
  panels: s.nodes.map((n) => [
    n.id,
    n.file,
    n.keyPath,
    n.control, [n.rect.x, n.rect.y, n.rect.w, n.rect.h],
    n.parentId,
    n.isFrame,
    n.shown,
  ]),
});
const deltas = (m: ReadonlyMap<string, Delta>) =>
  [...m]
    .map(([id, { dx, dy }]) => [id, dx + 0, dy + 0])
    .sort(([a], [b]) => (a! < b! ? -1 : 1));
const MODES: AlignMode[] = [
  "left",
  "right",
  "top",
  "bottom",
  "centerH",
  "centerV",
];

function moved(d: Dice, small: boolean): Case {
  const f = files(d, small);
  const env = d.pick(ENVS);
  const opts = { env: COND_ENVS[env], minmode: seldom(d, 0.4) };
  const s = scene(d, f, env, opts.minmode, small);
  const own = [
    ...new Set(
      Array.from({ length: s.nodes.length ? 1 + d.upTo(8) : 0 }, () =>
        d.upTo(s.nodes.length),
      ),
    ),
  ];
  const picked = own.map((at) => s.nodes[at]!);
  const by = [d.upTo(200) / 3 - 30, d.upTo(200) / 3 - 30] as [number, number];
  const all = [
    moveBy(picked, ...by),
    ...MODES.map((mode) => align(picked, mode)),
    distribute(picked, "x"),
    distribute(picked, "y"),
    stack(picked, "x", by[0]),
    stack(picked, "y", by[1]),
  ];
  const at = d.upTo(all.length);
  // Some are asked to go another way than the rest.
  const mixed = new Map([
    ...all[at]!,
    ...moveBy(picked.slice(0, d.upTo(3)), 9.5, -30),
  ]);
  const plan = planWrites(picked, s, mixed, f.io, opts);
  const members = seldom(d, 0.5)
    ? picked
        .slice(0, 2)
        .map((n) => ({ file: n.file, path: n.keyPath, pinned: [] }))
    : [];
  const taken: Block[] = [{ id: "x", name: "x", members, shared: {} }];
  return {
    ask: {
      scene: asked(s),
      own: f.own,
      names: f.names,
      env,
      minmode: opts.minmode,
      picked: own,
      by,
      at,
      odd: deltas(mixed),
      taken: members,
    },
    got: {
      bounds: picked.length ? boundsOf(picked) : null,
      all: all.map(deltas),
      plan: deltas(plan),
      files: Object.entries(
        applyWrites(picked, plan, s.screen.h / 480, f.io, opts),
      ),
      suggested: suggestSimilar(s, f.io, opts, taken).map((x) => [
        x.id,
        x.name,
        x.members.map(plain),
        x.nodeIds,
        Object.entries(x.shared),
        x.mixed,
      ]),
    },
  };
}

/** What an author does in the Blocks panel and the inspector. */
async function done(d: Dice, small: boolean): Promise<Case> {
  const f = files(d, small);
  const env = d.pick(ENVS);
  const minmode = seldom(d, 0.3);
  const store = useEditor.getState();
  const cache = baseCache as unknown as { ensure: () => Promise<void> };
  cache.ensure = async () => {};
  store.newProject();
  store.focusBlock(null);
  store.setView({ env, minmode });
  const s = scene(d, f, env, minmode, small);
  useEditor.setState({
    overlay: new Map(f.names.map((p) => [p, textContent(f.read(p)!)])),
    baseIndex: undefined,
  });
  let next = 0;
  Object.defineProperty(globalThis.crypto, "randomUUID", {
    value: () => `id${next++}`,
    configurable: true,
  });
  const said: unknown[] = [];
  const real = store.applyBatch;
  const texts = (of: Readonly<Record<string, string>>) =>
    // The order of a new block's own fields is another on the first save than on all after it.
    Object.entries(of).map(([p, text]) => [
      p,
      p === BLOCKS_FILE ? ordered(text) : text,
    ]);
  const ordered = (text: string) => {
    const blocks = (JSON.parse(text) as { blocks: Block[] }).blocks.map(
      ({ rule, ...rest }) => ({ ...rest, ...(rule ? { rule } : {}) }),
    );
    return serializeBlocksDoc({ version: 1, blocks });
  };
  useEditor.setState({
    applyBatch: (label, all, key) => {
      said.push([label, texts(all), key ?? null]);
      real(label, all, key);
    },
    writeText: (p, text, key) => {
      said.push([`Edit ${p}`, [[p, text]], key ?? null]);
      real("", { [p]: text });
    },
  });
  const steps: unknown[] = [];
  const got: unknown[] = [];
  const pool = members(d, f, env);
  if (!pool.length) pool.push({ file: MADE, path: ["x"], pinned: [] });
  const nodeOf = (m: BlockMember) => ({
    id: `${m.file}#x`,
    file: m.file,
    keyPath: m.path,
  });
  for (let n = small ? 4 : 2 + d.upTo(8); n > 0; n--) {
    const first = steps.length === 0;
    const id = d.pick(["id0", "id0", "id0", "id1", "id2"]);
    const m = d.pick(pool);
    const some = pool.filter(() => seldom(d, 0.6));
    const key = d.pick([
      "wide",
      "tall",
      "fgcolor",
      "xpos",
      d.pick(SHARABLE_KEYS),
    ]);
    const value = d.pick(VALUES);
    const what = first
      ? "create"
      : d.pick([
          "create",
          "preset",
          "refresh",
          "add",
          "remove",
          "rename",
          "delete",
          "set",
          "unshare",
          "share",
          "apply",
          "reapply",
          "edit",
          "edit",
          "follow",
          "settle",
          "panel",
          "panel",
          "panel",
          "arrange",
          "suggest",
        ]);
    const scope = d.pick(["block", "panel"] as const);
    const step: unknown[] = [what];
    said.length = 0;
    let more: unknown = null;
    const before = useEditor.getState().focusedBlockId;
    if (what === "create") {
      step.push(some.map(plain));
      more = actions.createBlock("New é", some).skipped;
    }
    if (what === "preset") {
      const preset = d.pick([...BLOCK_PRESETS.map((p) => p.id), "none"]);
      step.push(preset, useEditor.getState().paths());
      const made = await actions.createFromPreset(preset);
      if (presetById(preset)) more = made.skipped;
    }
    if (what === "refresh") {
      step.push(id, useEditor.getState().paths());
      await actions.refreshFromRule(id);
    }
    if (what === "add") {
      step.push(id, some.map(plain));
      actions.addToBlock(id, some);
    }
    if (what === "remove") {
      step.push(id, plain(m));
      actions.removeFromBlock(id, m);
    }
    if (what === "rename") {
      step.push(id, value);
      actions.renameBlock(id, value);
    }
    if (what === "delete") {
      step.push(id);
      actions.deleteBlock(id);
    }
    if (what === "set") {
      step.push(id, key, value);
      actions.setBlockValue(id, key, value);
    }
    if (what === "unshare") {
      step.push(id, key);
      actions.removeBlockKey(id, key);
    }
    if (what === "share") {
      const from = seldom(d, 0.5) ? m : undefined;
      step.push(id, key, from ? plain(from) : null);
      actions.addBlockKey(id, key, from);
    }
    if (what === "apply") {
      step.push(id, key);
      actions.applyBlockKey(id, key);
    }
    if (what === "reapply") {
      step.push(id);
      actions.reapplyBlock(id);
    }
    if (what === "edit") {
      step.push(id, plain(m), key, value, scope);
      actions.editMemberValue(id, m, key, value, scope);
    }
    if (what === "follow") {
      step.push(id, plain(m), key);
      actions.resetOverride(id, m, key);
    }
    if (what === "settle") {
      const all = actions.currentDrift(id);
      const at = all.length ? d.upTo(all.length) : 0;
      const how = d.pick(["block", "override", "revert"] as const);
      step.push(id, at, how);
      more = drifts(all);
      if (all.length) actions.resolveDrift(id, all[at]!, how);
    }
    if (what === "panel") {
      useTf2HudPrefs.setState({ blockScope: scope });
      step.push(plain(m), key, value, scope);
      writePanelProp(nodeOf(m), key, value);
    }
    if (what === "arrange") {
      const own = [
        ...new Set(
          Array.from({ length: s.nodes.length ? 2 + d.upTo(4) : 0 }, () =>
            d.upTo(s.nodes.length),
          ),
        ),
      ];
      const op = d.pick([
        { kind: "align", mode: d.pick(MODES) },
        { kind: "distribute", axis: d.pick(["x", "y"]) },
        { kind: "stack", axis: d.pick(["x", "y"]), gap: d.upTo(20) },
      ] as const) as actions.ArrangeOp;
      step.push(own, op);
      actions.arrangeNodes(
        own.map((at) => s.nodes[at]!),
        s,
        op,
      );
    }
    if (what === "suggest") {
      const name = d.pick(["Labels (3)", "Images(12)", "x ()", "(4)"]);
      step.push(name, some.map(plain));
      more = actions.createFromSuggestion({
        id: "",
        name,
        members: some,
        nodeIds: [],
        shared: {},
        mixed: [],
      }).skipped;
    }
    const doc = actions.readBlocksDoc();
    const inBlock = actions.blockOfMember(doc, m);
    const focus = useEditor.getState().focusedBlockId;
    steps.push({ step, focus: before, who: plain(m) });
    got.push([
      [...said],
      more,
      focus,
      inBlock ? inBlock.block.id : null,
      doc.blocks.map((b) => actions.nodesOfBlock(b, s).map((x) => x.id)),
    ]);
  }
  useEditor.setState({ applyBatch: real, writeText: store.writeText });
  return {
    ask: { steps, scene: asked(s), own: f.own, names: f.names, env, minmode },
    got,
  };
}

export async function* cases(count: number): AsyncGenerator<Case> {
  const kinds = [written, moved, done, written, moved, found, done];
  for (let i = 0; i < count; i++) {
    const d = dice(i * 4517 + 41);
    if (i % 9 === 8) yield doc(d);
    else yield await kinds[i % kinds.length]!(d, count <= KEPT);
  }
}
