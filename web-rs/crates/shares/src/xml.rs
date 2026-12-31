//! `lib/rss.ts` and the XML half of `lib/sitemap.ts`, to the byte.

use site_api::js::{self, At};

pub const SITE_URL: &str = "https://rmhstudios.com";

/// What XML 1.0 forbids, which user text can carry.
fn legal(c: char) -> bool {
    !matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')
}

fn escape_into(out: &mut String, raw: impl Iterator<Item = char>) {
    for c in raw {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&apos;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

/// A feed's escaping, which also drops what XML forbids.
pub fn feed_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    escape_into(&mut out, raw.chars().filter(|c| legal(*c)));
    out
}

/// A sitemap's, which does not.
pub fn escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    escape_into(&mut out, raw.chars());
    out
}

fn cdata(raw: &str) -> String {
    let legal: String = raw.chars().filter(|c| legal(*c)).collect();
    format!("<![CDATA[{}]]>", legal.replace("]]>", "]]]]><![CDATA[>"))
}

/// `toUTCString()`.
pub fn utc(at: At) -> String {
    let (year, month, day) = at.date();
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    // 1970 began on a Thursday.
    let weekdays = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    let weekday = weekdays[at.0.div_euclid(js::DAY).rem_euclid(7) as usize];
    let second = at.0.rem_euclid(js::DAY) / 1000;
    let sign = if year < 0 { "-" } else { "" };
    format!(
        "{weekday}, {day:02} {} {sign}{:04} {:02}:{:02}:{:02} GMT",
        months[(month - 1) as usize],
        year.abs(),
        second / 3600,
        second / 60 % 60,
        second % 60
    )
}

#[derive(Debug, Default)]
pub struct Item {
    pub title: String,
    pub link: String,
    pub guid: String,
    pub description: String,
    pub published: Option<At>,
    pub categories: Vec<String>,
    pub image: Option<String>,
}

pub struct Channel {
    pub title: String,
    pub link: String,
    pub feed: String,
    pub description: String,
    pub items: Vec<Item>,
}

/// `renderRssFeed`.
pub fn rss(channel: &Channel) -> String {
    let last = channel.items.iter().filter_map(|item| item.published).max();
    let items: Vec<String> = channel
        .items
        .iter()
        .map(|item| {
            let mut parts = vec![
                format!("      <title>{}</title>", feed_escape(&item.title)),
                format!("      <link>{}</link>", feed_escape(&item.link)),
                format!("      <guid isPermaLink=\"true\">{}</guid>", feed_escape(&item.guid)),
                format!("      <description>{}</description>", cdata(&item.description)),
            ];
            if let Some(at) = item.published {
                parts.push(format!("      <pubDate>{}</pubDate>", utc(at)));
            }
            for category in item.categories.iter().filter(|category| !category.is_empty()) {
                parts.push(format!("      <category>{}</category>", feed_escape(category)));
            }
            if let Some(image) = item.image.as_deref().filter(|image| !image.is_empty()) {
                parts.push(format!("      <enclosure url=\"{}\" type=\"image/jpeg\" />", feed_escape(image)));
            }
            format!("    <item>\n{}\n    </item>", parts.join("\n"))
        })
        .collect();
    let built = last.map(|at| format!("    <lastBuildDate>{}</lastBuildDate>\n", utc(at))).unwrap_or_default();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n  \
         <channel>\n    \
         <title>{}</title>\n    \
         <link>{}</link>\n    \
         <atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\" />\n    \
         <description>{}</description>\n    \
         <language>en</language>\n\
         {built}{}\n  \
         </channel>\n\
         </rss>\n",
        feed_escape(&channel.title),
        feed_escape(&channel.link),
        feed_escape(&channel.feed),
        feed_escape(&channel.description),
        items.join("\n")
    )
}

pub const URLSET_OPEN: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n";
pub const URLSET_CLOSE: &str = "\n</urlset>\n";

/// `renderUrlEntry` of a row: a path, when it changed, how often it does and what it is worth.
pub fn url(path: &str, changed: At, often: &str, priority: &str) -> String {
    format!(
        "  <url>\n    <loc>{}</loc>\n    <lastmod>{changed}</lastmod>\n    <changefreq>{often}</changefreq>\n    <priority>{priority}</priority>\n  </url>",
        escape(&format!("{SITE_URL}{path}"))
    )
}

/// `renderSitemapIndex`.
pub fn index(paths: &[String], now: At) -> String {
    let body: Vec<String> = paths
        .iter()
        .map(|path| {
            format!(
                "  <sitemap>\n    <loc>{}</loc>\n    <lastmod>{now}</lastmod>\n  </sitemap>",
                escape(&format!("{SITE_URL}{path}"))
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{}\n</sitemapindex>\n",
        body.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_as_javascript_writes_it() {
        assert_eq!(utc(At(0)), "Thu, 01 Jan 1970 00:00:00 GMT");
        let at = At::parse("2026-12-31T00:28:01.500Z").unwrap();
        assert_eq!(utc(at), "Thu, 31 Dec 2026 00:28:01 GMT");
    }

    #[test]
    fn what_a_member_wrote_cannot_break_out() {
        assert_eq!(cdata("a]]>b\u{1}"), "<![CDATA[a]]]]><![CDATA[>b]]>");
        assert_eq!(feed_escape("<a b='c'>&\0"), "&lt;a b=&apos;c&apos;&gt;&amp;");
    }
}
