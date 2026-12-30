//! Markdown as the previewer's React page rendered it: GitHub's flavour, by `markdown-rs` (the Rust twin of the
//! parser react-markdown stands on). Raw HTML that is typed stays text, and a dangerous address is emptied.

use markdown::{CompileOptions, Options, ParseOptions};

/// The html of `text`, its links opening in a tab of their own.
pub fn render(text: &str) -> String {
    let options = Options { parse: ParseOptions::gfm(), compile: CompileOptions::gfm() };
    // Only MDX, which is not switched on, can refuse.
    let html = markdown::to_html_with_options(text, &options).unwrap_or_default();
    // Typed `<` is written `&lt;`, so every tag here is the renderer's own. A footnote's jump stays on the page.
    html.replace(r#"<a href=""#, r#"<a target="_blank" rel="noreferrer noopener" href=""#)
        .replace(r##"<a target="_blank" rel="noreferrer noopener" href="#"##, r##"<a href="#"##)
}

/// The html as the proof shows it: the page has its own first heading, so a typed one is drawn as large but is not a
/// second `h1`. What is copied keeps it.
pub fn proof(html: &str) -> String {
    html.replace("<h1>", r#"<div class="tf-h1" role="heading" aria-level="2">"#).replace("</h1>", "</div>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_githubs_flavour() {
        let html = render("| a |\n| - |\n| 1 |\n\n- [x] done\n\n~~old~~ www.example.com\n\nA note[^1].\n\n[^1]: Here.");
        for part in ["<table>", "type=\"checkbox\"", "<del>old</del>", "href=\"http://www.example.com\"", "footnote"] {
            assert!(html.contains(part), "{part}: {html}");
        }
        assert!(html.contains("<a href=\"#user-content-fn-1\""), "{html}");
    }

    #[test]
    fn keeps_the_page_to_one_first_heading() {
        let html = proof(&render("# A\n\n`<h1>`"));
        assert!(!html.contains("<h1") && html.contains("aria-level=\"2\">A</div>"), "{html}");
        assert!(html.contains("&lt;h1&gt;"), "{html}");
    }

    #[test]
    fn never_runs_what_is_typed() {
        let html = render(
            "<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[x](javascript:alert(1))\n\n![y](data:text/html,1)",
        );
        assert!(!html.contains("<script") && !html.contains("<img src=x"), "{html}");
        assert!(!html.contains("javascript:") && !html.contains("data:text"), "{html}");
        assert!(html.contains("&lt;script&gt;"), "{html}");
    }
}
