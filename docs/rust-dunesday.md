# Dunesday in Rust

`/dunesday` is drawn by `web-rs/games/dunesday` on the kit ([Games in Rust](rust-games.md)): the desktop and every
program. React's page stays, and answers where Rust is off; a change goes into both. Its WebAssembly and script are
about 400 KB compressed, so `page.json` allows 420: React's page loads 534 KB of JavaScript in its first five seconds.

| Where                | What                                                                                      |
| -------------------- | ----------------------------------------------------------------------------------------- |
| `src/engine/`        | The plan (`state.rs`, `schedule.rs`), the files (`vfs.rs`), windows and prefs (`os.rs`)   |
| `src/ui/`            | Session screens, desktop, window manager, taskbar, Start, menus, scenery, sounds, sync    |
| `src/apps/`          | One module for each program                                                               |
| `tests/traces.rs`    | Stored plans read and planned as TypeScript does (`pnpm games:traces dunesday 2000`)      |
| `tests/*.rs`         | The desktop and programs pressed without a browser                                        |
| `e2e.mjs`            | In a browser: saves both ways with React, one call for each press, keys, drags, touch     |
| `features/dunesday/` | Manifest and catalog card. `components/dunesday/` and `lib/dunesday/` stay where they are |

## An app

An app is one module in `src/apps/` that implements `ui::app::App`. All are listed in `apps/mod.rs`: adding one changes
its own file (or folder), that list, a sheet import in `game.css` and its tests. `apps/run.rs` is the example with all
the parts.

- **State**: the struct. There is one for each window, made by `open(ctx)` and dropped with the window.
- **Messages**: `type Msg`. A view names one with `at.act(Msg::X)` in `data-do`, `data-input` (`"$value"`), `data-down`,
  `data-twice`, `data-over`, `data-out`, `data-drag` (`ui::msg::Drag`), `data-context` (`ui::msg::Pos::asked()`),
  `data-submit` or `data-keydown` (`"$key"`, with `data-listen="enter ctrl+s"`).
- **View**: `view(&At)`, markup from the state and `at.desk`. Words are `at.t`, with the React page's keys.
- **Keys**: `key(&Key)` outside fields while the window is active; `data-listen` for fields and Ctrl.
- **Saved data**: name the keys in `KEYS`, then `ctx.read` and `ctx.store`. Keep the TypeScript's key and shape.
- **Server**: `ctx.get`, `ctx.send`, `ctx.send_once` (own headers, no time limit). The answer is a message.
- **The rest**: `ctx.open`, `close`, `title`, `params`, `message`, `notify`, `sfx`, `later`, `copy`, `go`, `focus`,
  `desktop(Msg)`, and `closing` to keep a window open.

Shared state is `ctx.desk`: `book.state` is the plan (change it; the plan, progress, save, sync and achievements follow
when the message is done), `os` holds the files, windows, clipboard and prefs (saved by itself), `sync` the cloud slot
(`Msg::Sync` turns it on and off). Anything dragged and dropped goes through `desk.dragging` and `desk.drop_on`, so that
the Recycle Bin, folders and Videos behave alike everywhere.

## What the desktop does that the kit does not

- `ui/events.rs`: `data-context`, `data-twice`, `data-out`, `data-listen` with `data-keydown`. It sends at once, by a
  press on the view's own hidden element: a job's `send` waits a turn, and a key typed meanwhile overtakes it.
- `ui/pictures.rs`: `canvas data-pixels`, drawn once the view is shown (`Game::shown`); reading a picture and writing a
  PNG; Paint's canvas and Photos by `data-pointer` (`paint:<window>`, `photos:<window>`).
- The kit's `data-drag` gives the desktop `data-drag-all`.

## The programs

Lines are the TypeScript and CSS of `components/dunesday/`.

### 1. Planner and the marathon (about 4,000 lines)

`os/apps/{PlannerApp 325, CalendarApp 14, SyncApp 14, MessengerApp 8, PropertiesApp 242, PlayerApp 235, WelcomeApp 172}`,
`PlanControls 638`, `Schedule 677`, `StatusPanel 454`, `Connect 543`, `Buddy 368`, `AeroWindow 133`, `Segmented 68`,
`Win7Progress 49`, `MarathonLink 44`, `format 29`.

Touches the most shared state: `book.state`, `book.plan`, `sync`. Server calls: the assistant (`send_once`), the Discord
settings of sync. `State::share_code` is written; the calendar file (`buildIcs` in `lib/dunesday/state.ts`) is not.

### 2. Games (about 6,600 lines)

`os/apps/{cards.tsx 2308, SolitaireApp 1169, SpiderApp 1072, MinesweeperApp 1035, cards.css 521, minesweeper.css 458}`.

No shared state: its own storage keys and `ctx.sfx`. Cards are dragged with `data-drag`; a flag is `data-context`.

`apps/cards/` (the table both card games use), `solitaire`, `spider`, `minesweeper`. Their rules are held to the React
apps' by `trace-games.ts` and `tests/games.rs`, the screens by `tests/games_page.rs`.

### 3. Pictures (about 6,300 lines)

`os/apps/{PaintApp 3670, PhotosApp 1900, paint.css 744}`.

`apps/paint.rs` (with `paint/raster.rs`, which draws the picture itself) and `apps/photos.rs`, pressed in
`tests/pictures.rs`.

### 4. Files, web and tools (about 6,000 lines)

`os/apps/{CmdApp 1388, ExplorerApp 1262, NotepadApp 678, TaskMgrApp 651, CalculatorApp 615, IEApp 565, PersonalizeApp 214, utilities.css 671}`.

Shared: `os.vfs` (Explorer, Notepad, Cmd), `os.clipboard`, `os.windows` (Task Manager), `os.prefs` (Personalization),
the watch list (Explorer's Videos, its titles dropped as `Payload::Titles`). IE's frame may be no wider than today.

## What React's page does and this one does not

Decoration: bubbles rise and pop but do not shy away or get thrown, the wallpaper has no parallax, buttons have no water
ripple or tick, and a watched title bursts no confetti. Paint draws one pixel for one of CSS, where React's canvas has
up to two on a sharp screen; the pictures both save are the same size.
