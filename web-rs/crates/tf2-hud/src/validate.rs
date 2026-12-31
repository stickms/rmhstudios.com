//! What is wrong with a HUD: what makes the game pass over a file or draw a panel wrong, found before the author has to
//! start the game to see it.

use crate::cond::Env;
use crate::js::{compare, round};
use crate::kv::Doc;
use crate::project::paths::{Kind, ext, kind};
use crate::scene::{Read, image_path};
use crate::scheme::Scheme;

/// The worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Syntax,
    MissingBase,
    UnknownFont,
    UnknownColor,
    UnknownBorder,
    MissingTexture,
    Misplaced,
    UppercasePath,
    Oversized,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub code: Code,
    pub path: String,
    pub message: String,
    /// Line and column, from 1. Only a slip in the writing has them.
    pub line: Option<(usize, usize)>,
    /// Where the word is that it is about, in bytes.
    pub at: Option<usize>,
}

/// The project that is looked at.
#[derive(Clone, Copy)]
pub struct Project<'a> {
    pub read: Read<'a>,
    /// In bytes. None for a file that is not weighed, one of the game's own.
    pub size: &'a dyn Fn(&str) -> Option<f64>,
    pub exists: &'a dyn Fn(&str) -> bool,
    pub scheme: &'a Scheme,
    pub env: Env,
}

const TEXTURES: [&str; 5] = ["png", "jpg", "jpeg", "vtf", "vmt"];
const MB: f64 = 1_048_576.0;

/// What a key's value is a name of, by the key.
fn names(key: &str) -> Option<Code> {
    let key = key.to_ascii_lowercase();
    let begins = |with: &str| key.strip_prefix(with).is_some_and(|rest| rest.is_empty() || rest.starts_with('_'));
    let color = key.strip_suffix("_override").unwrap_or(&key);
    if begins("font") || key.ends_with("font") {
        Some(Code::UnknownFont)
    } else if ["color", "colour"].iter().any(|end| color.ends_with(end))
        || ["fgcolor", "bgcolor"].iter().any(|start| key.starts_with(start))
    {
        Some(Code::UnknownColor)
    } else if begins("border") {
        Some(Code::UnknownBorder)
    } else if matches!(key.as_str(), "image" | "icon" | "fg_image" | "bg_image" | "image_default") {
        Some(Code::MissingTexture)
    } else {
        None
    }
}

/// Animation scripts are a language of their own ([`Script`](crate::anim::Script)). The list of them is KeyValues.
fn is_animation(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
    name.starts_with("hudanimations") && name.ends_with(".txt") && name != "hudanimations_manifest.txt"
}

/// `Number.toFixed(1)`: of a half the larger.
fn tenths(n: f64) -> String {
    format!("{:.1}", round(n * 10.0) / 10.0)
}

/// Looks through the files at `paths`.
pub fn validate(paths: &[impl AsRef<str>], project: Project) -> Vec<Issue> {
    let mut out = Vec::new();
    for path in paths {
        look(path.as_ref(), project, &mut out);
    }
    kit::js::sort_by(&mut out, |a, b| {
        let paths = || compare(&a.path, &b.path, false);
        a.severity.cmp(&b.severity).then_with(paths).then(a.at.unwrap_or(0).cmp(&b.at.unwrap_or(0)))
    });
    out
}

fn look(path: &str, project: Project, out: &mut Vec<Issue>) {
    let mut push = |severity, code, message: String, at: Option<usize>| {
        out.push(Issue { severity, code, path: path.to_owned(), message, line: None, at });
    };
    let kind = kind(path);
    if path != path.to_lowercase() {
        let message = "Use lowercase paths — TF2 on Linux and macOS is case-sensitive.";
        push(Severity::Warning, Code::UppercasePath, message.into(), None);
    }
    if kind == Kind::Panel && !path.starts_with("resource/") && !path.starts_with("scripts/") {
        let message = "Panel files belong under resource/ (or scripts/ for layout files).";
        push(Severity::Warning, Code::Misplaced, message.into(), None);
    }
    let limit = match kind {
        Kind::Image => Some(("image", 8.0)),
        Kind::Sound => Some(("sound", 4.0)),
        Kind::Font => Some(("font", 6.0)),
        _ => None,
    };
    if let (Some((of, limit)), Some(size)) = (limit, (project.size)(path))
        && size > limit * MB
    {
        let message = format!("File is {} MB; keep {of} files under {limit} MB.", tenths(size / MB));
        push(Severity::Warning, Code::Oversized, message, None);
    }

    let ext = ext(path);
    if ext != "res" && ext != "txt" || is_animation(path) {
        return;
    }
    let Some(text) = (project.read)(path) else { return };
    let doc = Doc::read(text);
    out.extend(doc.problems.iter().map(|problem| Issue {
        severity: if problem.warning { Severity::Warning } else { Severity::Error },
        code: Code::Syntax,
        path: path.to_owned(),
        message: problem.message.clone(),
        line: Some((problem.line, problem.column)),
        at: Some(problem.at),
    }));
    if ext != "res" {
        return;
    }
    let mut push = |severity, code, message, at| {
        out.push(Issue { severity, code, path: path.to_owned(), message, line: None, at: Some(at) });
    };

    let folder = path.rfind('/').map_or("", |end| &path[..=end]);
    for root in doc.roots().filter(|root| root.key().eq_ignore_ascii_case("#base")) {
        let Some(token) = root.value_token() else { continue };
        let name = doc.says(token);
        let target = if name.contains('/') { name.to_owned() } else { [folder, name].concat() };
        if !(project.exists)(&target.replace('\\', "/")) {
            let message = format!("#base target \"{name}\" does not exist.");
            push(Severity::Warning, Code::MissingBase, message, token.start);
        }
    }

    // The scheme is where the names are made.
    if kind == Kind::Scheme {
        return;
    }
    let scheme = project.scheme;
    doc.top().walk(
        &mut |node, _| {
            let Some((token, code)) = node.value_token().zip(names(node.key())) else { return true };
            let value = doc.says(token);
            if value.is_empty() || !project.env.allows(node.cond()) {
                return true;
            }
            let there = match code {
                Code::UnknownFont => scheme.fonts.has(&value.to_lowercase()),
                Code::UnknownColor => scheme.color(Some(value)).is_some(),
                Code::UnknownBorder => scheme.borders.has(&value.to_lowercase()),
                _ => {
                    let image = image_path(value);
                    TEXTURES.iter().any(|ext| (project.exists)(&[&image, ".", ext].concat()))
                }
            };
            if !there {
                let (severity, message) = match code {
                    Code::UnknownFont => {
                        (Severity::Warning, format!("Font \"{value}\" is not defined in clientscheme.res."))
                    }
                    Code::UnknownColor => {
                        (Severity::Warning, format!("Colour \"{value}\" is not defined in the scheme."))
                    }
                    Code::UnknownBorder => {
                        (Severity::Warning, format!("Border \"{value}\" is not defined in the scheme."))
                    }
                    _ => (
                        Severity::Info,
                        format!("Texture \"{value}\" is not in this HUD — TF2's own copy is used if it exists."),
                    ),
                };
                push(severity, code, message, token.start);
            }
            true
        },
        0,
    );
}

/// How many errors, warnings and notes there are.
pub fn count(issues: &[Issue]) -> [usize; 3] {
    [Severity::Error, Severity::Warning, Severity::Info]
        .map(|severity| issues.iter().filter(|issue| issue.severity == severity).count())
}
