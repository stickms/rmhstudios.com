//! The document a post's code snippet runs as (`buildSrcdoc`, `lib/code-embed/shared.ts`).

/// No network of any kind, inline script and style only, `data:` and `blob:` media.
const CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; \
    media-src data: blob:; font-src data:; form-action 'none'; base-uri 'none'";

/// Keeps the writer's words from closing our own `<style>` or `<script>` early.
fn close_safe(text: &str, tag: &str) -> String {
    let close = ["</", tag].concat();
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, _) in lower.match_indices(&close) {
        out.push_str(&text[from..at]);
        out.push_str("<\\/");
        from = at + 2;
    }
    out.push_str(&text[from..]);
    out
}

/// The policy is the first element, so nothing the writer wrote runs before it applies.
pub fn srcdoc(html: &str, css: &str, js: &str) -> String {
    [
        r#"<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content=""#,
        CSP,
        r#""><meta name="viewport" content="width=device-width,initial-scale=1"><style>html{background:#fff;color:#111}body{margin:0;padding:8px;font-family:system-ui,sans-serif}"#,
        &close_safe(css, "style"),
        "</style></head><body>",
        html,
        "<script>",
        &close_safe(js, "script"),
        "</script></body></html>",
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snippet_cannot_close_its_own_wrappers() {
        let doc = srcdoc("<b>é</b>", "a{}</STYLE>", "'</script>'");
        assert!(doc.contains("a{}<\\/STYLE>") && doc.contains("'<\\/script>'") && doc.contains("<b>é</b>"));
        assert!(doc.find("Content-Security-Policy") < doc.find("<style>"));
    }
}
