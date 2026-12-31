//! The apps' titles, as `apps.tsx` says them.

use kit::T;

use crate::engine::apps::AppId;

pub fn app_title(t: T, app: AppId) -> &'static str {
    match app {
        AppId::Welcome => t.s("app-welcome", "Getting Started"),
        AppId::Planner => t.s("app-planner", "Dunesday Planner"),
        AppId::Calendar => t.s("app-calendar", "Marathon Calendar"),
        AppId::Explorer => t.s("app-explorer", "Windows Explorer"),
        AppId::Messenger => t.s("app-messenger", "Dunesday Messenger"),
        AppId::Sync => t.s("app-sync", "Sync Center"),
        AppId::Player => t.s("app-player", "Dunesday Media Player"),
        AppId::Notepad => t.s("app-notepad", "Notepad"),
        AppId::Paint => t.s("app-paint", "Paint"),
        AppId::Photos => t.s("app-photos", "Windows Photo Viewer"),
        AppId::Calculator => t.s("app-calculator", "Calculator"),
        AppId::Cmd => t.s("app-cmd", "Command Prompt"),
        AppId::Taskmgr => t.s("app-taskmgr", "Windows Task Manager"),
        AppId::Ie => t.s("app-ie", "Internet Explorer"),
        AppId::Minesweeper => t.s("app-minesweeper", "Minesweeper"),
        AppId::Solitaire => t.s("app-solitaire", "Solitaire"),
        AppId::Spider => t.s("app-spider", "Spider Solitaire"),
        AppId::Personalize => t.s("app-personalize", "Personalization"),
        AppId::Properties => t.s("app-properties", "Properties"),
        AppId::Aquarium => t.s("app-aquarium", "Aquarium"),
        AppId::About => t.s("app-about", "About Dunesday 7"),
        AppId::Run => t.s("app-run", "Run"),
        AppId::Dialog => t.s("app-dialog", "Dunesday 7"),
    }
}
