# Left to do: claude/port-q-tf2-a (tf2-c, the TF2 game page)

`/tf2/play` in Rust is `web-rs/games/tf2` over `web-rs/crates/tf2-play`. It is `unfinished` in its `page.json`, so
React answers the address for everybody. The switch is taking that line out.

- No TF2 files: the only map is the generated `koth_testmap` (`tf2-play/src/map.rs`). A published map package is not tried.
- Players and projectiles are boxes; no player, weapon, view, building or pickup models, no particle files.
- No sound at all.
- No prediction: this player is drawn where the last snapshot says.
- The HUD is a plain one (health, ammunition, hill clocks, kill feed): not the game's (`tf2-hud`), no scoreboard, chat, weapon row or damage numbers.
- The navigation mesh is made while the bots play.
- Dying and spectating: the camera sits over the body; no killer view or spectator cycling.
- Not looked at: Firefox, a phone and touch, Arabic, the size of the WebAssembly.
- The menu has no HUD settings of its own (the shell's options in a match have them) and no instant respawn (`Room` of `tf2-play` does not carry it); a room's password and privacy are put on what `rooms.rs` sends the hub.
- `rust-games.mjs --game tf2`: "to it and back" fails (view transition opt-in).
- The menu is a plain one, not `tf2-flow`'s main menu; no saved loadouts of the builder (`/tf2/loadout`), only a weapon per slot picked here.
- `tf2-play/src/data.rs` answers neither `GameData::held_item` nor `cosmetics`: an unlock is drawn as its slot's stock weapon, and nothing is worn. It takes the loadout catalog's models, styles and paints.
- Loadouts: weapons only (no cosmetics, paints or taunts); a change takes hold in the next match, and a match joined over a room keeps stock. Unlocks without a class of their own act as stock.
- The class and side menu opens with `,` and `.` whatever the key settings say; no voice menus, no Engineer or Spy menus.
- The menu lists every published map; only King of the Hill was tried. Rooms are the hl2 session's (`rooms.rs`).
