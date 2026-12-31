//! The game's menus as its own files have them, a player's HUD first: what stands where, what each entry does, and the
//! options with the console's variables behind them.

pub mod advanced;
pub mod keys;
pub mod loadout;
pub mod main_menu;
pub mod options;
pub mod source;

use crate::Game;

/// The loading screen's, which TF2 alone has here.
const LOADING: [&str; 6] = [
    "resource/ui/statsummary.res",
    "resource/ui/statsummary_embedded.res",
    "resource/ui/leaderboardentry.res",
    "resource/loadingdialognobanner.res",
    "resource/sourcescheme.res",
    "resource/sourceschemebase.res",
];

/// Every file that the menus of a game are made from.
pub fn files(game: Game) -> Vec<&'static str> {
    let mut out = vec!["resource/clientscheme.res", "resource/sourcescheme.res"];
    out.extend(main_menu::FILES);
    out.extend(options::OPTIONS.files.iter().map(|file| file.0));
    out.extend([keys::file(game), advanced::FILE, loadout::FILE]);
    if game == Game::Tf2 {
        out.extend(LOADING);
    }
    out
}
