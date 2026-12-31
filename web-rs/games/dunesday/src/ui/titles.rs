//! The apps' titles, as `apps.tsx` says them.

use kit::{T, use_t};

use crate::engine::apps::AppId;

/// React's desktop finds these in `common`, where the words it cannot place are kept.
pub(crate) fn common() -> T {
    use_t("common")
}

pub fn app_title(t: T, app: AppId) -> &'static str {
    match app {
        AppId::Welcome => common().s("app-welcome", "Getting Started"),
        AppId::Planner => common().s("app-planner", "Dunesday Planner"),
        AppId::Calendar => common().s("app-calendar", "Marathon Calendar"),
        AppId::Explorer => common().s("app-explorer", "Windows Explorer"),
        AppId::Messenger => common().s("app-messenger", "Dunesday Messenger"),
        AppId::Sync => common().s("app-sync", "Sync Center"),
        AppId::Player => common().s("app-player", "Dunesday Media Player"),
        AppId::Notepad => common().s("app-notepad", "Notepad"),
        AppId::Paint => t.s("app-paint", "Paint"),
        AppId::Photos => t.s("app-photos", "Windows Photo Viewer"),
        AppId::Calculator => common().s("app-calculator", "Calculator"),
        AppId::Cmd => t.s("app-cmd", "Command Prompt"),
        AppId::Taskmgr => t.s("app-taskmgr", "Windows Task Manager"),
        AppId::Ie => common().s("app-ie", "Internet Explorer"),
        AppId::Minesweeper => common().s("app-minesweeper", "Minesweeper"),
        AppId::Solitaire => common().s("app-solitaire", "Solitaire"),
        AppId::Spider => common().s("app-spider", "Spider Solitaire"),
        AppId::Personalize => common().s("app-personalize", "Personalization"),
        AppId::Properties => common().s("app-properties", "Properties"),
        AppId::Aquarium => common().s("app-aquarium", "Aquarium"),
        AppId::About => common().s("app-about", "About Dunesday 7"),
        AppId::Run => common().s("app-run", "Run"),
        AppId::Dialog => common().s("app-dialog", "Dunesday 7"),
    }
}
