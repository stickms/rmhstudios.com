/**
 * Seeded runs of the TypeScript chart editor, for the Rust one to repeat (`tests/editor.rs`).
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/slice-it-editor/trace.ts          # the runs kept
 *   ... trace.ts 500 /tmp/big.jsonl && EDITOR_TRACES=/tmp/big.jsonl cargo test -p slice-it-editor   # many more
 *
 * Each line is one run: the documents it opened with, then every step with its arguments, what it answered and a hash
 * of the state after it. With `FULL=1` the state is written in place of the hash, to find a difference.
 */
import { openSync, writeSync, closeSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { mulberry32 } from '@/lib/core/rng';

/* oxlint-disable typescript/no-explicit-any -- the store's shapes are compared, not typed */

async function main() {
  /* ─── the dice: one for the script's choices, one for `crypto` (the note ids) ─── */

  let ids = mulberry32(1);
  Object.defineProperty(globalThis, 'crypto', {
    configurable: true,
    value: {
      getRandomValues(out: Uint8Array) {
        for (let i = 0; i < out.length; i++) out[i] = Math.floor(ids() * 256);
        return out;
      },
    },
  });

  let sent: { url: string; method: string; body: unknown } | null = null;
  globalThis.fetch = (async (url: string, init: RequestInit) => {
    sent = {
      url: String(url),
      method: String(init?.method),
      body: init?.body ? JSON.parse(String(init.body)) : null,
    };
    return new Response(JSON.stringify({ charts: [], revisions: [] }), {
      status: 200,
      headers: { 'Content-Type': 'application/json' },
    });
  }) as typeof fetch;

  const E = '@features/slice-it/engine/editor';
  const { editorState } = await import(`${E}/store`);
  const commands = await import(`${E}/commands`);
  const nesting = await import(`${E}/nesting`);
  const snapping = await import(`${E}/snap`);
  const sv = await import(`${E}/sv`);
  const overview = await import(`${E}/overview`);
  const generate = await import(`${E}/generate`);
  const restore = await import(`${E}/restore`);
  const artefactsModule = await import(`${E}/artefacts`);
  const linting = await import(`${E}/lint`);
  const client = await import(`${E}/api-client`);
  const types = await import(`${E}/types`);
  const uuid = await import(`${E}/uuid`);
  const playtest = await import(`${E}/playtest`);

  /* ─── what is compared ─── */

  const view = new DataView(new ArrayBuffer(8));
  /** A number to the last bit. */
  const num = (x: number | null | undefined) => {
    if (x === null || x === undefined) return '-';
    view.setFloat64(0, x === 0 ? 0 : x);
    return view.getBigUint64(0).toString(16);
  };

  function stateText(): string {
    const s = editorState();
    const note = (n: any) =>
      [n.id, num(n.time), n.type, n.lane, num(n.duration), num(n.speedMultiplier), +!!n.selected, +!!n.auto].join(',');
    const charts = ['easy', 'normal', 'hard', 'expert']
      .map((d) => `${d}:${+s.charts[d].dirty}:${s.charts[d].notes.map(note).join(';')}`)
      .join('|');
    const timing = s.timingPoints.map((p: any) => [num(p.time), num(p.bpm), num(p.meter)].join(',')).join(';');
    const svs = s.svPoints.map((p: any) => [num(p.time), num(p.multiplier)].join(',')).join(';');
    const history = [s.undoStack, s.redoStack].map((stack: any[]) => stack.map((c) => c.kind).join(','));
    return [charts, timing, svs, ...history, s.revision, s.lastSavedRevision, num(s.playhead), num(s.zoom)].join('\n');
  }

  function fnv(text: string): string {
    let hash = 0x811c9dc5;
    for (let i = 0; i < text.length; i++) hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193) >>> 0;
    return hash.toString(16);
  }

  const full = process.env.FULL === '1';
  const digest = (text: string) => (full ? text : fnv(text));

  /* ─── one run ─── */

  const DIFFICULTIES = ['easy', 'normal', 'hard', 'expert'] as const;
  const KINDS = ['STANDARD', 'MOVING', 'LONG', 'SILENT', 'SPEED', 'BOMB', 'SWITCH'] as const;

  async function run(seed: number, steps: number) {
    const random = mulberry32(seed * 7919);
    ids = mulberry32(seed);
    const int = (n: number) => Math.floor(random() * n);
    const pick = <T>(list: readonly T[]): T => list[int(list.length)]!;
    const chance = (p: number) => random() < p;

    const duration = 20 + int(50) + (chance(0.5) ? 0 : random());
    const bpm = pick([60, 90, 120, 128, 174.5, 93.3]);
    const beat = 60 / bpm;
    const aTime = () =>
      chance(0.7)
        ? Math.round(int(Math.floor(duration / beat) * 4) * (beat / 4) * 1e6) / 1e6
        : Math.round(random() * duration * 1000) / 1000;
    const keys = pick([2, 2, 2, 4, 1]);

    // A chart of the server's: nested, mostly.
    const expert = Array.from({ length: int(60) }, (_, i) => {
      const type = chance(0.75) ? 'STANDARD' : pick(KINDS);
      return {
        id: `s${i}`,
        time: aTime(),
        type,
        lane: int(keys),
        ...(type === 'LONG' ? { duration: pick([0.1, 0.25, 0.5, 1.5]) } : {}),
        ...(type === 'SPEED' ? { speedMultiplier: 1.5 } : {}),
      };
    });
    const tier = (from: any[], keep: number) => from.filter(() => chance(keep));
    const hard = tier(expert, 0.8);
    const normal = tier(hard, 0.7);
    const easy = tier(normal, 0.6);
    const timingPoints = chance(0.5)
      ? []
      : [
          { time: 0, bpm, meter: pick([3, 4]) },
          ...(chance(0.6) ? [{ time: duration / 2, bpm: bpm * pick([0.5, 1.5, 1.1]), meter: 4 }] : []),
        ];
    const svPoints = chance(0.6) ? [] : [{ time: aTime(), multiplier: pick([0.5, 2]) }];
    const rows = chance(0.9) ? DIFFICULTIES : DIFFICULTIES.slice(1);
    const dtos = rows.map((difficulty) => ({
      id: `chart-${difficulty}`,
      difficulty,
      keys,
      name: difficulty,
      status: pick(['draft', 'public']),
      rating: chance(0.5) ? null : 3.5,
      isGenerated: chance(0.7),
      notes: { easy, normal, hard, expert }[difficulty],
      timingPoints,
      svPoints,
    }));
    const song = {
      id: `song ${seed}/x`,
      title: 'T',
      artist: 'A',
      duration,
      bpm,
      audioUrl: '/a.mp3',
    };
    editorState().reset();
    editorState().load(client.toLoadPayload(song as any, dtos as any));

    // The stored analysis the generator runs from.
    const analysis = chance(0.3)
      ? null
      : {
          beats: Array.from({ length: Math.floor(duration / beat) }, (_, i) => i * beat),
          slices: chance(0.5)
            ? expert.map((s) => ({ ...s, quant: pick([1, 2, 3, 4, 6, 8, 16]) }))
            : { easy: [], normal: [], hard: [], expert: [] as any[] },
          artefacts: {
            envelope: {
              rate: 50,
              data: Buffer.from(Array.from({ length: int(40) }, () => int(256))).toString('base64'),
            },
            onsets: Array.from({ length: int(20) }, () => ({
              t: aTime(),
              s: random(),
              l: random(),
              h: random(),
              k: chance(0.5),
            })),
            sections: [{ start: 0, end: duration, label: 'A', energy: 0.5 }],
          },
        };
    const fallback = types.toSlices(editorState().charts.expert.notes);
    const built = artefactsModule.buildArtefacts(
      { songId: song.id, duration, bpm, fallbackSlices: fallback },
      analysis as any,
    );
    const artefactText = [
      built.beats.map(num).join(','),
      built.pool
        .map((n: any) => [num(n.time), num(n.strength), n.beatIndex, num(n.fraction), num(n.beatLength)])
        .join(';'),
      Array.from(built.envelope.bytes).join(','),
      built.ghosts.map((g: any) => [num(g.time), num(g.strength), g.lane, +g.kept]).join(';'),
      built.source,
    ].join('\n');

    const opening = {
      song,
      dtos,
      analysis,
      fallback,
      artefacts: digest(artefactText),
      state: digest(stateText()),
    };
    const out: unknown[] = [];
    let saved: any = null;
    let version: any[] | null = null;

    for (let step = 0; step < steps; step++) {
      const s = editorState();
      const notes: any[] = s.charts[s.active].notes;
      const selected = notes.filter((n) => n.selected);
      const some = () => {
        if (notes.length === 0) return [];
        if (chance(0.4)) {
          const at = int(notes.length);
          return notes.slice(at, at + 1 + int(8)).map((n) => n.id);
        }
        return notes.filter(() => chance(0.2)).map((n) => n.id);
      };
      const op: string = pick([
        'place',
        'place',
        'place',
        'delete',
        'move',
        'move',
        'drag',
        'retype',
        'duration',
        'select',
        'select',
        'select',
        'selectAll',
        'clearSelection',
        'undo',
        'undo',
        'redo',
        'redo',
        'copy',
        'cut',
        'paste',
        'paste',
        'duplicate',
        'mirror',
        'quantize',
        'scale',
        'insertTime',
        'removeTime',
        'playhead',
        'snap',
        'nesting',
        'active',
        'timing',
        'sv',
        'repair',
        'generate',
        'keepVersion',
        'restore',
        'send',
        'saved',
        'save',
        'lint',
        'pure',
      ]);
      let args: any = {};
      let answer: unknown = null;
      switch (op) {
        case 'place': {
          const type = chance(0.7) ? 'STANDARD' : pick(KINDS);
          args = {
            note: {
              id: uuid.newNoteId(),
              time: chance(0.2) && notes.length ? pick(notes).time : aTime(),
              type,
              lane: int(s.keys),
              auto: false,
              ...(type === 'LONG' ? { duration: pick([0.1, 0.5, 1]) } : {}),
            },
          };
          s.apply(nesting.nestedPlace(s.nestingMode, s.charts, s.active, args.note));
          break;
        }
        case 'delete':
          s.apply(nesting.nestedDelete(s.nestingMode, s.charts, s.active, selected));
          break;
        case 'move':
        case 'drag': {
          args = {
            dt: chance(0.3) ? 0 : (int(9) - 4) * (beat / 4) + (chance(0.2) ? random() : 0),
            dl: int(3) - 1,
          };
          args.merge = op === 'drag';
          s.apply(nesting.nestedMove(s.nestingMode, s.charts, s.active, selected, args.dt, args.dl, s.keys), {
            merge: args.merge,
          });
          break;
        }
        case 'retype':
          args = { type: pick(KINDS) };
          if (selected.length) s.apply(commands.retypeNotes(s.active, selected, args.type));
          break;
        case 'duration':
          args = { duration: random() * 2 - 0.2 };
          if (selected.length) s.apply(commands.setDuration(s.active, selected, args.duration));
          break;
        case 'select':
          args = { ids: some(), mode: pick(['replace', 'add', 'toggle']) };
          s.setSelection(args.ids, args.mode);
          break;
        case 'selectAll':
          s.selectAll();
          break;
        case 'clearSelection':
          s.clearSelection();
          break;
        case 'undo':
          s.undo();
          break;
        case 'redo':
          s.redo();
          break;
        case 'copy':
          answer = s.copy();
          break;
        case 'cut':
          answer = s.cut();
          break;
        case 'paste':
          args = { mirrored: chance(0.3) };
          answer = s.paste(args.mirrored);
          break;
        case 'duplicate':
          answer = s.duplicate();
          break;
        case 'mirror':
          answer = s.mirror();
          break;
        case 'quantize':
          answer = s.quantize();
          break;
        case 'scale':
          args = { percent: 30 + random() * 200 };
          answer = s.scaleTiming(args.percent);
          break;
        case 'insertTime':
          answer = s.insertTime();
          break;
        case 'removeTime':
          answer = s.removeTime();
          break;
        case 'playhead':
          args = {
            at: chance(0.5) && notes.length ? pick(notes).time : random() * duration * 1.1 - 1,
            zoom: random() * 8,
          };
          s.setPlayhead(args.at);
          s.setZoom(args.zoom);
          break;
        case 'snap':
          args = { snap: pick(types.SNAP_DIVISIONS), enabled: chance(0.7) };
          s.setSnap(args.snap);
          s.setSnapEnabled(args.enabled);
          break;
        case 'nesting':
          args = { mode: pick(['cascade', 'cascade', 'warn', 'off']) };
          s.setNestingMode(args.mode);
          break;
        case 'active':
          args = { difficulty: pick(DIFFICULTIES) };
          s.setActive(args.difficulty);
          break;
        case 'timing':
          args = {
            points: [
              { time: 0, bpm: pick([60, 100, 150.5]), meter: 4 },
              ...(chance(0.5) ? [{ time: aTime(), bpm: 180, meter: 3 }] : []),
            ].sort((a, b) => a.time - b.time),
          };
          s.setTimingPoints(args.points);
          break;
        case 'sv': {
          args = {
            time: aTime(),
            multiplier: random() * 10,
            remove: chance(0.3),
          };
          const next = args.remove
            ? sv.withoutSvPoint(s.svPoints, s.svPoints[0]?.time ?? args.time)
            : sv.withSvPoint(s.svPoints, {
                time: args.time,
                multiplier: args.multiplier,
              });
          s.setSvPoints(next);
          break;
        }
        case 'repair':
          s.apply(nesting.repairNesting(s.charts));
          break;
        case 'generate': {
          const scope = pick([
            { kind: 'replace-all' },
            { kind: 'auto-only' },
            {
              kind: 'range',
              start: duration * 0.2,
              end: duration * 0.6,
              preserveEdited: chance(0.5),
            },
            { kind: 'fill-gaps', minGapSeconds: pick([0, 0.5, 2]) },
          ] as const);
          args = {
            options: {
              scope,
              difficulty: pick(['all', 'all', ...DIFFICULTIES]),
              densityBias: int(7) - 3,
              cascade: chance(0.8),
              seed: int(100000),
            },
            apply: chance(0.8),
          };
          const plan = generate.buildGeneratePlan(s.charts, built.pool, duration, args.options);
          answer = {
            generated: plan.totalGenerated,
            kept: plan.totalKeptAuthored,
            removed: plan.totalRemoved,
            added: DIFFICULTIES.map((d) => plan.byDifficulty[d].added.length),
          };
          if (args.apply) s.apply(generate.planCommand(s.charts, plan));
          break;
        }
        case 'keepVersion':
          version = types.toSlices(notes);
          args = {};
          break;
        case 'restore': {
          if (!version) break;
          const plan = restore.versionPreviewPlan(s.active, notes, version);
          answer = {
            added: plan.added.length,
            removed: plan.removed.length,
            kept: plan.keptAuthored,
          };
          s.apply(restore.restoreVersionCommand(s.active, notes, version));
          break;
        }
        case 'send':
          saved = {
            revision: s.revision,
            lists: DIFFICULTIES.filter(() => chance(0.7)).map((d) => [d, s.charts[d].notes]),
          };
          args = { difficulties: saved.lists.map((l: any) => l[0]) };
          break;
        case 'saved':
          if (saved) s.markSaved(saved.revision, Object.fromEntries(saved.lists));
          break;
        case 'save': {
          args = {
            kind: pick(['autosave', 'manual', 'publish']),
            label: pick([undefined, '', 'v1 "é"']),
            timing: chance(0.7),
            status: pick(['public', 'draft']),
          };
          const requests: unknown[] = [];
          await client.saveChart({
            chartId: s.chartIds[s.active] ?? 'none',
            notes: types.toSlices(notes),
            kind: args.kind,
            label: args.label,
            ...(args.timing ? { timingPoints: s.timingPoints, svPoints: s.svPoints } : {}),
          });
          requests.push(sent);
          await client.publishChart('a b', args.status);
          requests.push(sent);
          await client.listRevisions('c/1');
          requests.push({ ...sent!, body: null });
          answer = requests;
          break;
        }
        case 'lint': {
          const request = linting.buildLintRequest({
            charts: s.charts,
            timingPoints: s.timingPoints,
            duration,
            revision: s.revision,
            checkNesting: s.nestingMode !== 'off',
          });
          const result = linting.runLint(request);
          s.setLint(result);
          const finding = (f: any) =>
            [f.difficulty, f.code, f.severity, f.noteId ?? '-', num(f.time), f.message].join(',');
          const issues = linting.issuesByNote(result, s.active);
          const order = overview.issueOrder(notes, issues);
          const current = chance(0.5) && order.length ? pick<any>(order).noteId : null;
          args = { current };
          const bins = overview.densityBins(
            notes.map((n) => n.time),
            duration,
            2,
          );
          const wire = linting.lintWireChart({
            difficulty: s.active,
            notes,
            duration,
            timingPoints: s.timingPoints,
            bpm,
          });
          answer = digest(
            [
              result.findings.map(finding).join('\n'),
              `${result.errors} ${result.warnings} ${result.blocked}`,
              DIFFICULTIES.map((d) => `${result.perDifficulty[d].errors}/${result.perDifficulty[d].warnings}`).join(
                ' ',
              ),
              linting
                .groupFindings(result)
                .map((g: any) => `${g.code}*${g.findings.length}`)
                .join(' '),
              order.map((r: any) => `${r.noteId}:${r.severity}`).join(' '),
              overview.nextIssue(order, s.playhead, current)?.noteId ?? '-',
              overview.prevIssue(order, s.playhead, current)?.noteId ?? '-',
              overview.errorTimes(result.findings, s.active).map(num).join(' '),
              bins.map((b: any) => `${b.count}${b.over ? '!' : ''}`).join(' '),
              overview
                .densestStretches(bins)
                .map((d: any) => `${d.start}-${d.end}:${d.notes}:${num(d.nps)}`)
                .join(' '),
              wire.map((f: any) => [f.code, f.noteId ?? '-', num(f.time), f.message].join(',')).join('\n'),
              nesting
                .checkNesting(s.charts)
                .map((v: any) => `${v.difficulty}:${v.noteId}`)
                .join(' '),
            ].join('\n'),
          );
          break;
        }
        case 'pure': {
          const points = s.timingPoints;
          const t = random() * duration * 1.2 - 2;
          const beats = random() * 200 - 10;
          const division = pick(types.SNAP_DIVISIONS) as number;
          const zoomed = chance(0.2) ? duration : random() * 8;
          const max = pick([2000, 50]);
          const table = sv.buildSvTable(s.svPoints);
          const fraction = random() * 1.4 - 0.2;
          args = { t, beats, division, span: zoomed, max, fraction };
          const bar = snapping.barBeatAt(t, points);
          const range = playtest.selectionRange();
          answer = digest(
            [
              num(snapping.beatAt(t, points)),
              num(snapping.timeAtBeat(beats, points)),
              num(snapping.snapTime(t, division as any, points)),
              num(snapping.snapStepSeconds(t, division as any, points)),
              num(snapping.meterAt(t, points)),
              snapping.quantizationOf(t, points),
              snapping.gridWeight(Math.round(beats * 2) / 2, 3),
              [bar.bar, bar.beat, bar.fraction].map(num).join(' '),
              snapping
                .gridLines(t, t + zoomed, division as any, points, max)
                .map((l: any) => `${num(l.time)}:${num(l.beat)}:${l.weight}`)
                .join(' '),
              table.cumulative.map(num).join(' '),
              num(sv.svAt(table, t)),
              num(sv.scrollOffset(table, t, s.playhead)),
              num(sv.timeAtScroll(table, t)),
              overview.clockText(t),
              num(overview.timeAtFraction(fraction, duration)),
              range ? `${num(range.start)} ${num(range.end)}` : '-',
            ].join('\n'),
          );
          break;
        }
      }
      out.push({ op, args, answer, state: digest(stateText()) });
    }
    return { seed, opening, steps: out };
  }

  const count = Number(process.argv[2] ?? 6);
  const steps = Number(process.argv[4] ?? 120);
  const path = process.argv[3] ?? join(import.meta.dirname, 'tests/editor.jsonl');
  const file = openSync(path, 'w');
  for (let seed = 1; seed <= count; seed++) writeSync(file, `${JSON.stringify(await run(seed, steps))}\n`);
  closeSync(file);
  process.exit(0);
}

// Only when run: `scripts/web-rs/__tests__/games.test.ts` imports every game's `trace.ts`, and this one has no `trace`
// of that kind.
if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
