//! The desktop's state (`components/dunesday/os/store.ts` and `actions.ts`): the open windows, the files, where the
//! icons are and how it all looks. What lasts is stored under `dunesday:os` as zustand wrote it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::apps::AppId;
use super::value::Object;
use super::vfs::{self, Vfs};

pub const STORAGE_KEY: &str = "dunesday:os";
pub const TASKBAR_H: f64 = 40.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Snap {
    Left,
    Right,
    Max,
}

/// Per-window input: a folder to open, a file to edit, a title's id.
pub type Params = BTreeMap<String, String>;

pub fn params(all: &[(&str, &str)]) -> Params {
    all.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub id: u32,
    pub app: AppId,
    pub params: Params,
    /// In place of the app's title.
    pub title: Option<String>,
    pub rect: Rect,
    pub z: u32,
    pub min: bool,
    pub max: bool,
    /// Left or right. `Max` is `max`.
    pub snap: Option<Snap>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub col: i64,
    pub row: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offset {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    /// `meadow`, `arrakis`, `aurora` or `harmony`.
    pub wallpaper: String,
    /// `sky`, `twilight`, `seafoam`, `leaf`, `ruby`, `gold`, `slate` or `violet`.
    pub glass: String,
    pub transparency: bool,
    /// `small`, `medium` or `large`.
    pub icon_size: String,
    pub screensaver_min: f64,
    pub text_scale: f64,
    pub high_contrast: bool,
    pub show_gadgets: bool,
    pub auto_arrange: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            wallpaper: "meadow".to_owned(),
            glass: "sky".to_owned(),
            transparency: true,
            icon_size: "medium".to_owned(),
            screensaver_min: 0.0,
            text_scale: 1.0,
            high_contrast: false,
            show_gadgets: true,
            auto_arrange: false,
        }
    }
}

impl Prefs {
    fn read(o: &Object) -> Self {
        let d = Self::default();
        Self {
            wallpaper: o.get("wallpaper").unwrap_or(d.wallpaper),
            glass: o.get("glass").unwrap_or(d.glass),
            transparency: o.get("transparency").unwrap_or(d.transparency),
            icon_size: o.get("iconSize").unwrap_or(d.icon_size),
            screensaver_min: o.get("screensaverMin").unwrap_or(d.screensaver_min),
            text_scale: o.get("textScale").unwrap_or(d.text_scale),
            high_contrast: o.get("highContrast").unwrap_or(d.high_contrast),
            show_gadgets: o.get("showGadgets").unwrap_or(d.show_gadgets),
            auto_arrange: o.get("autoArrange").unwrap_or(d.auto_arrange),
        }
    }
}

/// Files held for pasting.
#[derive(Clone, Debug, PartialEq)]
pub struct Clipboard {
    pub cut: bool,
    pub ids: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Os {
    // The session: logging off closes it all.
    pub windows: Vec<Win>,
    z_top: u32,
    next: u32,
    pub active: Option<u32>,
    pub peek: bool,
    pub snap_preview: Option<Snap>,
    pub clipboard: Option<Clipboard>,
    // What lasts.
    pub vfs: Vfs,
    pub vfs_user: Option<String>,
    pub icon_pos: BTreeMap<String, Cell>,
    pub gadget_pos: BTreeMap<String, Offset>,
    pub placements: BTreeMap<String, Rect>,
    pub prefs: Prefs,
    pub first_run: bool,
}

impl Default for Os {
    fn default() -> Self {
        Self {
            windows: Vec::new(),
            z_top: 10,
            next: 0,
            active: None,
            peek: false,
            snap_preview: None,
            clipboard: None,
            vfs: Vfs::new(),
            vfs_user: None,
            icon_pos: BTreeMap::new(),
            gadget_pos: BTreeMap::new(),
            placements: BTreeMap::new(),
            prefs: Prefs::default(),
            first_run: true,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Kept<'a> {
    vfs: &'a Vfs,
    vfs_user: &'a Option<String>,
    icon_pos: &'a BTreeMap<String, Cell>,
    gadget_pos: &'a BTreeMap<String, Offset>,
    placements: &'a BTreeMap<String, Rect>,
    prefs: &'a Prefs,
    first_run: bool,
}

#[derive(Serialize)]
struct Envelope<'a> {
    state: Kept<'a>,
    version: u32,
}

impl Os {
    /// The stored desktop. Another version than 1 is not read, as zustand has it.
    pub fn read(text: Option<&str>) -> Self {
        let mut os = Self::default();
        let Some(all) = text.map(Object::read).filter(|all| all.get::<f64>("version") == Some(1.0)) else { return os };
        let s = all.object("state");
        os.vfs = s.record("vfs");
        os.vfs_user = s.get("vfsUser");
        os.icon_pos = s.record("iconPos");
        os.gadget_pos = s.record("gadgetPos");
        os.placements = s.record("placements");
        os.prefs = Prefs::read(&s.object("prefs"));
        os.first_run = s.get("firstRun").unwrap_or(true);
        os
    }

    pub fn write(&self) -> String {
        let state = Kept {
            vfs: &self.vfs,
            vfs_user: &self.vfs_user,
            icon_pos: &self.icon_pos,
            gadget_pos: &self.gadget_pos,
            placements: &self.placements,
            prefs: &self.prefs,
            first_run: self.first_run,
        };
        kit::json::write(&Envelope { state, version: 1 }).unwrap_or_default()
    }

    pub fn win(&self, id: u32) -> Option<&Win> {
        self.windows.iter().find(|w| w.id == id)
    }
    pub fn win_mut(&mut self, id: u32) -> Option<&mut Win> {
        self.windows.iter_mut().find(|w| w.id == id)
    }
    fn raise(&mut self, id: u32) {
        self.z_top += 1;
        let z = self.z_top;
        if let Some(w) = self.win_mut(id) {
            (w.z, w.min) = (z, false);
            self.active = Some(id);
        }
    }

    /// `openApp`: a window of the app's size in the middle of a desk `width` by `height`, each a step off the last.
    /// An app with one window raises the one that has these params; the flag says a new one was made.
    pub fn open(&mut self, app: AppId, params: Params, title: Option<String>, width: f64, height: f64) -> (u32, bool) {
        let def = app.def();
        if !def.many
            && let Some(id) = self.windows.iter().find(|w| w.app == app && w.params == params).map(|w| w.id)
        {
            self.raise(id);
            return (id, false);
        }
        let desk = height - TASKBAR_H;
        let (w, h) = (def.size.0.min(width - 16.0), def.size.1.min(desk - 16.0));
        let offset = ((self.windows.len() % 6) * 26) as f64;
        let rect = Rect {
            x: super::round((width - w) / 2.0).max(68.0 - offset) + offset - 60.0,
            y: super::round((desk - h) / 2.0).max(48.0 - offset) + offset - 40.0,
            w,
            h,
        };
        let rect = Rect { x: rect.x.max(8.0), y: rect.y.max(8.0), ..rect };
        self.next += 1;
        self.z_top += 1;
        let id = self.next;
        let z = self.z_top;
        self.windows.push(Win { id, app, params, title, rect, z, min: false, max: false, snap: None });
        self.active = Some(id);
        (id, true)
    }

    fn top(&self) -> Option<u32> {
        self.windows.iter().filter(|w| !w.min).max_by_key(|w| w.z).map(|w| w.id)
    }
    pub fn close(&mut self, id: u32) {
        self.windows.retain(|w| w.id != id);
        if self.active == Some(id) {
            self.active = self.top();
        }
    }
    pub fn focus(&mut self, id: Option<u32>) {
        match id {
            Some(id) => {
                self.peek = false;
                self.raise(id);
            }
            None => self.active = None,
        }
    }
    pub fn minimize(&mut self, id: u32) {
        if let Some(w) = self.win_mut(id) {
            w.min = true;
        }
        self.active = self.top();
    }
    pub fn toggle_max(&mut self, id: u32) {
        if let Some(w) = self.win_mut(id) {
            (w.max, w.snap) = (!w.max, None);
        }
    }
    pub fn set_snap(&mut self, id: u32, snap: Option<Snap>) {
        if let Some(w) = self.win_mut(id) {
            match snap {
                Some(Snap::Max) => (w.max, w.snap) = (true, None),
                other => (w.max, w.snap) = (false, other),
            }
        }
    }
    /// Where a window was put, which is remembered for its app.
    pub fn set_rect(&mut self, id: u32, rect: Rect) {
        let Some(w) = self.win_mut(id) else { return };
        w.rect = rect;
        let app = w.app.name().to_owned();
        self.placements.insert(app, rect);
    }
    pub fn show_desktop(&mut self) {
        let any = self.windows.iter().any(|w| !w.min);
        self.windows.iter_mut().for_each(|w| w.min = any);
        (self.active, self.peek) = (None, false);
    }
    pub fn end_session(&mut self) {
        self.windows.clear();
        (self.active, self.peek, self.snap_preview, self.clipboard) = (None, false, None, None);
    }

    /// The tree is there, and the profile folder is named after whoever is logged on.
    pub fn ensure_files(&mut self, user: &str, shortcuts: &[(&str, &str)], ids: &mut vfs::Ids) {
        if !self.vfs.contains_key(vfs::ROOT) {
            self.vfs = vfs::seed(user, shortcuts, ids);
            self.vfs_user = Some(user.to_owned());
        } else if self.vfs_user.as_deref() != Some(user)
            && let Some(home) = self.vfs.get_mut(vfs::HOME)
        {
            home.name = user.to_owned();
            self.vfs_user = Some(user.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_open_focus_snap_and_close() {
        let mut os = Os::default();
        let (a, new) = os.open(AppId::Run, Params::new(), None, 1280.0, 800.0);
        assert!(new);
        assert_eq!(os.open(AppId::Run, Params::new(), None, 1280.0, 800.0), (a, false));
        let (b, _) = os.open(AppId::Notepad, Params::new(), None, 1280.0, 800.0);
        let (c, _) = os.open(AppId::Notepad, Params::new(), None, 1280.0, 800.0);
        assert_ne!(b, c);
        os.minimize(c);
        assert_eq!(os.active, Some(b));
        os.focus(Some(a));
        assert!(os.win(a).unwrap().z > os.win(b).unwrap().z);
        os.set_snap(a, Some(Snap::Left));
        os.toggle_max(a);
        assert_eq!((os.win(a).unwrap().max, os.win(a).unwrap().snap), (true, None));
        os.show_desktop();
        assert!(os.windows.iter().all(|w| w.min));
        os.close(a);
        assert_eq!(os.windows.len(), 2);
    }

    #[test]
    fn what_zustand_wrote_is_read_and_written_back() {
        let text = r#"{"state":{"vfs":{},"vfsUser":"Ada","iconPos":{"a":{"col":1,"row":2}},"gadgetPos":{},"placements":{},"prefs":{"glass":"ruby","textScale":1.25},"firstRun":false},"version":1}"#;
        let os = Os::read(Some(text));
        assert_eq!((os.prefs.glass.as_str(), os.prefs.text_scale, os.first_run), ("ruby", 1.25, false));
        assert_eq!(os.prefs.wallpaper, "meadow");
        let back = os.write();
        assert!(back.starts_with(r#"{"state":{"vfs":{},"vfsUser":"Ada","iconPos":{"a":{"col":1,"row":2}}"#), "{back}");
        assert!(back.ends_with(r#""firstRun":false},"version":1}"#), "{back}");
        assert!(Os::read(Some(r#"{"state":{"firstRun":false},"version":2}"#)).first_run);
    }
}
