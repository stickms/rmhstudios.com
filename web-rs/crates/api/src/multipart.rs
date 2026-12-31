//! `request.formData()` for `multipart/form-data`: the fields of a form and the files in it. An endpoint takes a
//! `Form`, says how large its body may be (`.most_body(n)`), and reads the parts by their names.

use bytes::Bytes;

use crate::endpoint::{Given, Input, Invalid};

/// More than any form of the site has.
const MOST_PARTS: usize = 1000;

#[derive(Debug)]
pub struct Part {
    pub name: String,
    /// With one, it is a file (`instanceof File`).
    pub filename: Option<String>,
    /// What the sender says it is. **Never believed**: `media::sniff_image` and its like say what a file is.
    pub content_type: String,
    pub data: Bytes,
}

/// The parts of a body. None when it is no form, where `formData()` throws: say what Node's endpoint says then.
#[derive(Debug)]
pub struct Form(pub Option<Vec<Part>>);

impl Input for Form {
    const BODY: bool = true;
    const RAW: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Form(boundary(given.content_type).and_then(|boundary| parse(given.raw, &boundary))))
    }
}

impl Form {
    pub fn parts(&self) -> &[Part] {
        self.0.as_deref().unwrap_or_default()
    }

    /// `formData.get(name)` when it is a file that is not empty.
    pub fn file(&self, name: &str) -> Option<&Part> {
        let part = self.parts().iter().find(|part| part.name == name)?;
        (part.filename.is_some() && !part.data.is_empty()).then_some(part)
    }

    /// `formData.getAll(name)`, the files that are not empty.
    pub fn files<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Part> {
        self.parts().iter().filter(move |part| part.name == name && part.filename.is_some() && !part.data.is_empty())
    }

    /// `formData.get(name)` when it is a string.
    pub fn text(&self, name: &str) -> Option<String> {
        let part = self.parts().iter().find(|part| part.name == name)?;
        part.filename.is_none().then(|| String::from_utf8_lossy(&part.data).into_owned())
    }
}

fn boundary(content_type: &str) -> Option<String> {
    let (kind, rest) = content_type.split_once(';')?;
    if !kind.trim().eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }
    let value = rest.split(';').find_map(|param| {
        let (name, value) = param.split_once('=')?;
        name.trim().eq_ignore_ascii_case("boundary").then(|| value.trim().trim_matches('"'))
    })?;
    (1..=200).contains(&value.len()).then(|| value.to_owned())
}

fn find(body: &[u8], what: &[u8], from: usize) -> Option<usize> {
    let first = *what.first()?;
    let mut at = from;
    loop {
        at += body.get(at..)?.iter().position(|byte| *byte == first)?;
        if body.get(at..)?.starts_with(what) {
            return Some(at);
        }
        at += 1;
    }
}

/// `name="…"` of a `Content-Disposition`, with the three things a browser escapes undone.
fn quoted(line: &str, name: &str) -> Option<String> {
    let from = line.find(&format!("; {name}=\""))? + name.len() + 4;
    let value = &line[from..from + line[from..].find('"')?];
    Some(value.replace("%22", "\"").replace("%0D", "\r").replace("%0A", "\n"))
}

fn parse(body: &Bytes, boundary: &str) -> Option<Vec<Part>> {
    let dashes = format!("--{boundary}");
    let between = format!("\r\n{dashes}");
    let mut at = find(body, dashes.as_bytes(), 0)? + dashes.len();
    let mut parts = Vec::new();
    loop {
        if body.get(at..)?.starts_with(b"--") {
            return Some(parts);
        }
        if !body.get(at..)?.starts_with(b"\r\n") || parts.len() >= MOST_PARTS {
            return None;
        }
        at += 2;
        let head_end = find(body, b"\r\n\r\n", at)?;
        if head_end - at > 8192 {
            return None;
        }
        let head = String::from_utf8_lossy(&body[at..head_end]).into_owned();
        let (mut name, mut filename, mut content_type) = (None, None, String::new());
        for line in head.split("\r\n") {
            let (header, value) = line.split_once(':')?;
            if header.eq_ignore_ascii_case("content-disposition") {
                let value = value.trim();
                if !value.starts_with("form-data") {
                    return None;
                }
                name = quoted(value, "name");
                filename = quoted(value, "filename");
            } else if header.eq_ignore_ascii_case("content-type") {
                content_type = value.trim().to_owned();
            }
        }
        let start = head_end + 4;
        let end = find(body, between.as_bytes(), start)?;
        parts.push(Part { name: name?, filename, content_type, data: body.slice(start..end) });
        at = end + between.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_with_a_field_and_two_files() {
        let body = Bytes::from_static(
            b"--x\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\nhi\r\n--x\r\nContent-Disposition: form-data; name=\"f\"; filename=\"p.png\"\r\nContent-Type: image/png\r\n\r\n\x89P\r\n--y\r\n--x\r\nContent-Disposition: form-data; name=\"f\"; filename=\"e\"\r\n\r\n\r\n--x--\r\n",
        );
        let form = Form(parse(&body, &boundary("multipart/form-data; boundary=x").unwrap()));
        assert_eq!(form.text("a").as_deref(), Some("hi"));
        assert_eq!(form.file("f").map(|part| &part.data[..]), Some(&b"\x89P\r\n--y"[..]));
        assert_eq!(form.files("f").count(), 1);
        assert!(form.file("a").is_none() && form.text("f").is_none());
        assert!(boundary("application/json").is_none());
        assert!(parse(&Bytes::from_static(b"--x\r\nbroken"), "x").is_none());
    }
}
