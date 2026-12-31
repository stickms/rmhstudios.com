/** The made maps that `modes.ts` and the match host's recorder (source-server) play on. */
type Kv = [string, string][];

/** A map of one kind: KOTH, arena, five points, two attack/defend stages, capture the flag, or payload. */
export function build(kind: number, r: () => number) {
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const L = 900;
  const boxes = [
    [-L, -256, -64, L, 256, 0],
    [-L - 64, -256, 0, -L, 256, 512],
    [L, -256, 0, L + 64, 256, 512],
    [-L, -320, 0, L, -256, 512],
    [-L, 256, 0, L, 320, 512],
  ];
  const models: number[][] = [];
  const entities: Kv[] = [[["classname", "worldspawn"]]];
  const add = (cls: string, kv: Record<string, string>) =>
    entities.push([["classname", cls], ...Object.entries(kv)]);
  if (kind >= 4) {
    for (let i = 0; i < 16; i++) {
      const team = i % 2 ? 3 : 2;
      add("info_player_teamspawn", {
        origin: `${(team === 2 ? -1 : 1) * (kind === 4 ? int(560, 700) : int(720, 860))} ${int(-200, 200)} ${int(1, 30)}`,
        angles: `0 ${team === 2 ? 0 : 180} 0`,
        TeamNum: `${team}`,
      });
    }
    add("math_counter", { targetname: "count" });
    if (kind === 4) {
      for (const team of [2, 3]) {
        const side = team === 2 ? -1 : 1;
        add("item_teamflag", {
          targetname: `flag${team}`,
          origin: `${side * 800} 0 16`,
          TeamNum: `${team}`,
          ReturnTime: `${pick([5, 10, 60])}`,
          OnPickUp: "count,Add,1,0,-1",
          OnDrop: "count,Add,3,0,-1",
          OnReturn: "count,Add,5,0,-1",
          OnCapture: "count,Add,7,0,-1",
        });
        models.push([side * 800 - 60, -100 + side * 120, 0, side * 800 + 60, 100 + side * 120, 100]);
        add("func_capturezone", { model: `*${models.length}`, TeamNum: `${team}`, OnCapture: "count,Add,11,0,-1" });
      }
    } else {
      const nodes = 7;
      const x = (i: number) => -600 + 200 * i;
      for (let i = 0; i < nodes; i++)
        add("path_track", {
          targetname: `pt${i}`,
          origin: `${x(i)} 0 8`,
          ...(i + 1 < nodes ? { target: `pt${i + 1}` } : {}),
          spawnflags: i === 4 ? pick(["0", "32"]) : "0",
          OnPass: "count,Add,3,0,-1",
        });
      models.push([-48, -32, 0, 48, 32, 40]);
      add("func_tracktrain", {
        targetname: "cart",
        model: `*${models.length}`,
        target: "pt0",
        startspeed: `${pick([60, 90])}`,
        speed: "0",
        height: "4",
        wheels: "60",
        velocitytype: "0",
        orientationtype: "1",
        spawnflags: "514",
      });
      models.push([-90, -90, -10, 90, 90, 90]);
      add("trigger_capture_area", {
        model: `*${models.length}`,
        parentname: "cart",
        area_cap_point: "cpcart",
        area_time_to_cap: "10000",
        team_numcap_3: "1",
        team_cancap_2: "0",
        team_cancap_3: "1",
      });
      add("mapobj_cart_dispenser", { parentname: "cart", TeamNum: "3", origin: `${x(0)} 0 40` });
      const names = ["cpcart", "cp0", "cp1"];
      names.forEach((n, i) =>
        add("team_control_point", {
          targetname: n,
          origin: `${i === 0 ? -900 : x(i === 1 ? 3 : 6)} ${i === 0 ? 200 : 0} 0`,
          point_default_owner: "2",
          point_index: `${i === 0 ? 0 : i}`,
          point_start_locked: "0",
          ...(i === 0 ? { spawnflags: "1" } : {}),
        }),
      );
      add("team_train_watcher", {
        train: "cart",
        start_node: "pt0",
        goal_node: `pt${nodes - 1}`,
        linked_pathtrack_1: "pt3",
        linked_cp_1: "cp0",
        linked_pathtrack_2: `pt${nodes - 1}`,
        linked_cp_2: "cp1",
        handle_train_movement: "1",
        train_can_recede: "1",
        hud_min_speed_level_1: "1",
        hud_min_speed_level_2: "40",
        hud_min_speed_level_3: "60",
        speed_forward_modifier: "1",
        train_recede_time: `${pick([0, 3])}`,
      });
      add("team_control_point_master", { targetname: "master", cpm_restrict_team_cap_win: "2" });
      add("team_round_timer", {
        targetname: "clock",
        timer_length: `${pick([15, 40])}`,
        setup_length: "0",
        show_in_hud: "1",
        start_paused: "0",
        OnFinished: "win,RoundWin,,0,-1",
      });
    }
    add("game_round_win", { targetname: "win", TeamNum: "2", force_map_reset: "1" });
    return { boxes, models, entities, names: ["a"] };
  }
  const count = kind === 0 || kind === 1 ? 1 : kind === 2 ? 5 : 4;
  const names = Array.from({ length: count }, (_, i) => `cp${i}`);
  const at = (i: number) =>
    count === 1 ? 0 : Math.round(-600 + (1200 * i) / (count - 1));
  for (let i = 0; i < 16; i++) {
    const team = i % 2 ? 3 : 2;
    const side = team === 2 ? -1 : 1;
    add("info_player_teamspawn", {
      origin: `${side * (count === 1 ? int(250, 500) : int(720, 860))} ${int(-200, 200)} ${int(1, 30)}`,
      angles: `0 ${team === 2 ? 0 : 180} 0`,
      TeamNum: `${team}`,
    });
  }
  // Spawns tied to points and to rounds.
  if (kind === 2 || kind === 3) {
    for (let i = 0; i < count; i++)
      for (const team of [2, 3])
        add("info_player_teamspawn", {
          origin: `${at(i) + (team === 2 ? -90 : 90)} ${int(-200, 200)} 8`,
          TeamNum: `${team}`,
          controlpoint: names[i]!,
        });
  }
  if (kind === 3) {
    add("info_player_teamspawn", {
      origin: "-800 100 8",
      TeamNum: "2",
      round_redspawn: "stage_a",
    });
    add("info_player_teamspawn", {
      origin: "-500 100 8",
      TeamNum: "3",
      round_bluespawn: "stage_b",
    });
  }
  const unlocked = () => ({
    OnCapTeam1: "count,Add,1,0,-1",
    OnCapTeam2: "count,Add,100,0,-1",
    OnCapReset: "count,Add,3,0,-1",
    OnUnlocked: "count,Add,5,0,-1",
  });
  for (let i = 0; i < count; i++) {
    const owner = kind === 2 ? (i < 2 ? 2 : i > 2 ? 3 : 0) : kind === 3 ? 3 : 0;
    const previous: Record<string, string> = {};
    if (kind === 3 && i > 0) previous["team_previouspoint_2_0"] = names[i - 1]!;
    add("team_control_point", {
      targetname: names[i]!,
      origin: `${at(i)} 0 0`,
      point_default_owner: `${owner}`,
      point_index: `${i}`,
      point_printname: pick(["", `Point ${i}`, `Point ${i}`]),
      point_start_locked: kind === 1 ? "1" : "0",
      team_timedpoints_2: "1",
      team_model_2: "models/red.mdl",
      team_capsound_3: "Announcer.Cap",
      team_icon_2: "icon_red",
      spawnflags: `${pick([0, 0, 8])}`,
      ...previous,
      ...unlocked(),
      ...(kind === 0
        ? {
            OnOwnerChangedToTeam1: "tf_gamerules,SetRedKothClockActive,,0,-1",
            OnOwnerChangedToTeam2: "tf_gamerules,SetBlueKothClockActive,,0,-1",
          }
        : {}),
    });
    models.push([at(i) - 80, -100, 0, at(i) + 80, 100, 120]);
    add("trigger_capture_area", {
      model: `*${models.length}`,
      area_cap_point: names[i]!,
      area_time_to_cap: pick(["1", "2", "3"]),
      team_numcap_2: pick(["1", "1", "2"]),
      team_numcap_3: "1",
      team_cancap_2: "1",
      team_cancap_3: kind === 3 ? "1" : pick(["1", "1", "1"]),
      team_startcap_2: "1",
      team_spawn_2: pick(["0", "2", "-1"]),
      OnStartCap: "count,Add,7,0,-1",
      OnBreakCap: "count,Add,11,0,-1",
      OnEndCap: "count,Add,13,0,-1",
    });
  }
  add("math_counter", { targetname: "count" });
  add("team_control_point_master", {
    targetname: "master",
    ...(kind === 3 ? { cpm_restrict_team_cap_win: "3" } : {}),
    score_style: pick(["0", "1"]),
    caplayout: "0 1 2",
    OnWonByTeam1: "count,Add,1000,0,-1",
  });
  if (kind === 0)
    add("tf_logic_koth", {
      timer_length: pick(["12", "20"]),
      unlock_point: pick(["0", "3"]),
    });
  if (kind === 1)
    add("tf_logic_arena", {
      CapEnableDelay: "4",
      capenabledelay: "4",
      OnCapEnabled: "cp0,SetLocked,0,0,-1",
    });
  if (kind === 3) {
    add("team_control_point_round", {
      targetname: "stage_a",
      cpr_cp_names: "cp0 cp1",
      cpr_priority: "2",
      cpr_restrict_team_cap_win: "3",
      OnStart: "count,Add,17,0,-1",
    });
    add("team_control_point_round", {
      targetname: "stage_b",
      cpr_cp_names: "cp2 cp3",
      cpr_priority: "1",
      cpr_restrict_team_cap_win: "3",
      OnEnd: "count,Add,19,0,-1",
    });
  }
  if (kind === 3 || (kind === 2 && r() < 0.6)) {
    add("team_round_timer", {
      targetname: "clock",
      timer_length: `${pick([15, 25, 40])}`,
      max_length: pick(["0", "60"]),
      setup_length: kind === 3 ? "3" : "0",
      show_in_hud: "1",
      start_paused: "0",
      OnFinished: kind === 3 ? "win,RoundWin,,0,-1" : "count,Add,23,0,-1",
      OnSetupFinished: "count,Add,29,0,-1",
      On5SecRemain: "count,Add,31,0,-1",
    });
  }
  add("game_round_win", {
    targetname: "win",
    TeamNum: "2",
    force_map_reset: "1",
    OnRoundWin: "count,Add,37,0,-1",
  });
  return { boxes, models, entities, names };
}
