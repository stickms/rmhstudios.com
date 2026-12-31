//! What `pack-client` and `pack-games` share (`scripts/web-rs/client.mjs` and `games.mjs`).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use base64::Engine as _;
use sha2::{Digest as _, Sha256};

pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const TARGET: &str = "wasm32-unknown-unknown";

/// What `wasm-opt` may find in the code.
pub const FEATURES: [&str; 6] =
    ["bulk-memory", "multivalue", "mutable-globals", "nontrapping-float-to-int", "reference-types", "sign-ext"];

/// The Cargo workspace, `web-rs`.
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Where Cargo builds.
pub fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| workspace().join("target"), PathBuf::from)
}

/// Whether an environment variable is there and not empty.
fn set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|value| !value.is_empty())
}

/// Whether this build is for what ships.
pub fn strict() -> bool {
    set("CI") || set("WEB_RS_STRICT")
}

/// A command run in the workspace, which says what it says.
pub fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.current_dir(workspace()).stdin(Stdio::null());
    command
}

pub fn run(command: &mut Command) -> Result {
    let status = command.status()?;
    if !status.success() {
        return Err(format!("{command:?} failed: {status}").into());
    }
    Ok(())
}

/// `from` made small by `wasm-opt`, or as it is where a local build has no `wasm-opt`.
pub fn wasm_opt(from: &Path, to: &Path, more: &[&str], label: &str) -> Result<Vec<u8>> {
    let mut opt = command("wasm-opt");
    opt.arg("-Oz");
    opt.args(FEATURES.iter().chain(more).map(|f| format!("--enable-{f}")));
    opt.args([from.as_os_str(), OsStr::new("-o"), to.as_os_str()]);
    match opt.status() {
        Ok(status) if status.success() => Ok(fs::read(to)?),
        Ok(status) => Err(format!("wasm-opt failed: {status}").into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound && !strict() => {
            eprintln!("[{label}] no wasm-opt here: the file is larger than the one that ships");
            Ok(fs::read(from)?)
        }
        Err(error) => Err(error.into()),
    }
}

/// Writes `content` and its brotli form as `<stem>-<hash of the content>.<extension>`. Gives the name, and the size of
/// the brotli form in KB.
pub fn write_named(out: &Path, stem: &str, extension: &str, content: &[u8], quick: bool) -> Result<(String, f64)> {
    let digest = Sha256::digest(content);
    let hash = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
    let name = format!("{stem}-{}.{extension}", &hash[..10]);
    let params = brotli::enc::BrotliEncoderParams {
        quality: if quick { 1 } else { 11 },
        size_hint: content.len(),
        ..Default::default()
    };
    let mut small = Vec::new();
    brotli::BrotliCompress(&mut &*content, &mut small, &params)?;
    fs::write(out.join(&name), content)?;
    fs::write(out.join(format!("{name}.br")), &small)?;
    Ok((name, small.len() as f64 / 1024.0))
}

/// The names in a folder, sorted.
pub fn names(folder: &Path) -> Result<Vec<String>> {
    let mut names = fs::read_dir(folder)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

/// A temporary folder, gone when this is dropped.
pub struct Work(pub PathBuf);

impl Work {
    pub fn new(prefix: &str) -> Result<Self> {
        let now = std::time::UNIX_EPOCH.elapsed()?.as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}{}-{now}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
