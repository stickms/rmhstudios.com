//! Emscripten's in-memory filesystem, as the vendored love.js exports it (`Module.FS`). Every call is synchronous.

use js_sys::{Array, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};

use super::js::{self, call, get};

#[derive(Clone)]
pub struct Fs(pub JsValue);

pub type Done<T> = Result<T, JsValue>;

impl Fs {
    pub fn exists(&self, path: &str) -> bool {
        call(&self.0, "analyzePath", &[&path.into()]).is_ok_and(|found| get(&found, "exists").is_truthy())
    }

    pub fn mkdir(&self, path: &str) -> Done<()> {
        call(&self.0, "mkdir", &[&path.into()]).map(drop)
    }

    /// Every directory of `path` that is not there yet.
    pub fn mkdirp(&self, path: &str) -> Done<()> {
        let mut at = String::new();
        for part in path.split('/').filter(|p| !p.is_empty()) {
            at.push('/');
            at.push_str(part);
            if !self.exists(&at) {
                self.mkdir(&at)?;
            }
        }
        Ok(())
    }

    /// The directory `path` is in.
    pub fn mkdirs_for(&self, path: &str) -> Done<()> {
        self.mkdirp(path.rfind('/').and_then(|at| path.get(..at)).unwrap_or_default())
    }

    pub fn write(&self, path: &str, data: &Uint8Array) -> Done<()> {
        call(&self.0, "writeFile", &[&path.into(), data]).map(drop)
    }

    pub fn write_bytes(&self, path: &str, data: &[u8]) -> Done<()> {
        self.write(path, &Uint8Array::from(data))
    }

    pub fn write_text(&self, path: &str, text: &str) -> Done<()> {
        call(&self.0, "writeFile", &[&path.into(), &text.into()]).map(drop)
    }

    pub fn read(&self, path: &str) -> Done<Uint8Array> {
        call(&self.0, "readFile", &[&path.into()])?.dyn_into()
    }

    /// A file's text, or None while it is absent.
    pub fn read_text(&self, path: &str) -> Option<String> {
        if !self.exists(path) {
            return None;
        }
        self.read(path).ok().map(|bytes| js::text_of(&bytes))
    }

    pub fn readdir(&self, path: &str) -> Done<Vec<String>> {
        let list: Array = call(&self.0, "readdir", &[&path.into()])?.dyn_into()?;
        Ok(list.iter().filter_map(|name| name.as_string()).filter(|n| n != "." && n != "..").collect())
    }

    pub fn unlink(&self, path: &str) -> Done<()> {
        call(&self.0, "unlink", &[&path.into()]).map(drop)
    }

    pub fn rmdir(&self, path: &str) -> Done<()> {
        call(&self.0, "rmdir", &[&path.into()]).map(drop)
    }

    pub fn is_dir(&self, path: &str) -> Done<bool> {
        let mode = get(&call(&self.0, "stat", &[&path.into()])?, "mode");
        Ok(call(&self.0, "isDir", &[&mode])?.is_truthy())
    }

    /// Modification time, ms since 1970.
    pub fn mtime(&self, path: &str) -> Done<f64> {
        let time = get(&call(&self.0, "stat", &[&path.into()])?, "mtime");
        call(&time, "getTime", &[])?.as_f64().ok_or(JsValue::NULL)
    }

    pub fn utime(&self, path: &str, atime: f64, mtime: f64) -> Done<()> {
        call(&self.0, "utime", &[&path.into(), &atime.into(), &mtime.into()]).map(drop)
    }

    /// `syncfs(populate, callback)`: the callback gets the error, or nothing.
    pub fn syncfs(&self, populate: bool, then: JsValue) -> Done<()> {
        call(&self.0, "syncfs", &[&populate.into(), &then]).map(drop)
    }

    pub fn tracking_delegate(&self) -> Option<JsValue> {
        Some(get(&self.0, "trackingDelegate")).filter(JsValue::is_object)
    }

    /// Every file under `dir`, as (name from `dir`, whole path).
    pub fn list_files(&self, dir: &str) -> Done<Vec<(String, String)>> {
        let mut out = Vec::new();
        if self.exists(dir) {
            self.list_into(dir, "", &mut out)?;
        }
        Ok(out)
    }

    fn list_into(&self, dir: &str, prefix: &str, out: &mut Vec<(String, String)>) -> Done<()> {
        for entry in self.readdir(dir)? {
            let path = [dir, "/", &entry].concat();
            let name = [prefix, &entry].concat();
            if self.is_dir(&path)? {
                self.list_into(&path, &[&name, "/"].concat(), out)?;
            } else {
                out.push((name, path));
            }
        }
        Ok(())
    }
}
