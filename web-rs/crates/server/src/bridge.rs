//! What the Vite build hands over (`scripts/web-rs/bridge.ts`).

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;
use site_api::endpoint::Endpoint;
use site_api::{Api, Build, Security};
use site_ui::dates::DayWords;
use site_ui::i18n::{Catalog, Locale, URL_LOCALES};
use site_ui::pages::Answer;

use crate::critical::{Names, Sheet};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bridge {
    pub site_sheet: String,
    pub latin_font: String,
    pub bold_font: String,
    /// Adaptive Intelligence's own faces, preloaded on its pages.
    #[serde(default)]
    pub adaptive_fonts: Vec<String>,
    /// RMH Elections' own faces, preloaded on its pages.
    #[serde(default)]
    pub elections_fonts: Vec<String>,
    /// RMH Deadlock's own faces, preloaded on its pages.
    #[serde(default)]
    pub deadlock_fonts: Vec<String>,
    pub css_cookie: CssCookie,
    /// The text of each stylesheet a first visit gets in the page.
    #[serde(skip)]
    pub inlined: HashMap<String, Sheet>,
    /// What the scripts that run before the first paint may name.
    #[serde(skip)]
    pub named: Names,
    /// The pages' own stylesheets without their comments, by their text.
    #[serde(skip)]
    sheets: HashMap<&'static str, String>,
    /// Linked after a route's sheets on a page with script, for what the script draws.
    pub scripted_sheets: Vec<String>,
    /// And on a member's page after those.
    pub member_sheets: Vec<String>,
    /// The stylesheets of each React route, in order.
    pub css: HashMap<String, Vec<String>>,
    /// The faces each brand site's route preloads: its pages are [bare](site_ui::Page::bare).
    #[serde(default)]
    pub route_fonts: HashMap<String, Vec<String>>,
    pub prepaint: Prepaint,
    pub json_ld: String,
    pub speculation_rules: String,
    pub view_transition_css: String,
    /// The share pictures made for a page and those under it, by path (`lib/og/static-card-index.ts`).
    cards: HashMap<String, Card>,
    card_version: String,
    pub csp: Csp,
    #[serde(default)]
    pub ads: bool,
    /// The realtime hub a member's browser connects to, on a build that has one (`VITE_SOCKET_URL`).
    #[serde(default)]
    pub hub: Option<Hub>,
    /// The script that plays the idle takeover, a widget of the island build.
    #[serde(default)]
    pub idle: Option<String>,
    /// The script that moves the navigation (docs/design/navigation.md), another.
    #[serde(default)]
    pub planet: Option<String>,
    /// The script that fills a place for an advertisement, for a page with one. None in a build that serves no ads.
    #[serde(default)]
    pub ad: Option<String>,
    /// What the API's codes say (`lib/errors/codes.ts`).
    #[serde(default)]
    pub refusals: HashMap<String, crate::refusal::Refusal>,
    /// What the API needs of the build. Taken once.
    #[serde(default)]
    api: Option<Build>,
    /// What the share cards need of the build. Taken once.
    #[serde(default)]
    share_cards: Option<site_cards::Data>,
    catalogs: HashMap<String, Catalog>,
    days: HashMap<String, DayWords>,
    #[serde(default)]
    games: Option<site_ui::pages::games::Catalogue>,
    store: Option<site_ui::pages::games_store::Shelves>,
    #[serde(default)]
    tools: Option<site_ui::pages::tools::Catalogue>,
    /// What pages take from the React app's modules, by name.
    #[serde(default)]
    data: HashMap<String, serde_json::Value>,
    #[serde(skip)]
    pub data_answers: HashMap<String, Answer>,
}

#[derive(Deserialize, serde::Serialize)]
pub struct Hub {
    pub url: String,
    pub protocol: String,
}

#[derive(Deserialize)]
pub struct CssCookie {
    pub value: String,
    pub script: String,
}

#[derive(Deserialize)]
struct Card {
    file: String,
    version: String,
}

#[derive(Deserialize)]
pub struct Prepaint {
    pub config: String,
    pub head: String,
    pub body: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Csp {
    pub enforced: String,
    pub report_only: String,
    pub reporting_endpoints: String,
    /// The report-only policy with no hashes of the static documents and no nonce.
    pub bare: String,
}

/// `css` without its comments, line breaks and indents. Text in quotes stays as it is.
fn shortened(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    let mut quote = None;
    while let Some(c) = rest.chars().next() {
        if quote.is_none()
            && let Some(comment) = rest.strip_prefix("/*")
        {
            rest = comment.split_once("*/").map_or("", |(_, after)| after);
            continue;
        }
        rest = &rest[c.len_utf8()..];
        match quote {
            Some(open) if c == open => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            None if c.is_whitespace() => {
                if !out.is_empty() && !out.ends_with([' ', '{', '}', ';', ',']) {
                    out.push(' ');
                }
                continue;
            }
            None if matches!(c, '{' | '}') && out.ends_with(' ') => drop(out.pop()),
            _ => {}
        }
        out.push(c);
    }
    out
}

impl Bridge {
    /// Reads the file and checks that it has what every page needs, so a build that lost something fails to start
    /// (and a deploy stops at its health check) instead of serving unstyled pages.
    pub fn load(path: &Path) -> Result<&'static Bridge, String> {
        let text = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut bridge: Bridge = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for page in site_ui::pages::PAGES {
            if !bridge.css.contains_key(page.route) {
                return Err(format!("{} names no stylesheets for {}", path.display(), page.route));
            }
            if let Some(name) = page.data.filter(|name| !bridge.data.contains_key(*name)) {
                return Err(format!("{} has no data for {name}", path.display()));
            }
        }
        if !bridge.data.contains_key("shell") {
            return Err(format!("{} has no data for the shell", path.display()));
        }
        bridge.data_answers = std::mem::take(&mut bridge.data)
            .into_iter()
            .map(|(name, value)| (name, Answer { status: 200, body: value.to_string().into_bytes().into() }))
            .collect();
        if std::env::var("INLINE_CRITICAL_CSS").as_deref() != Ok("0") {
            let public = path.parent().unwrap_or(path).join("../public");
            for sheet in site_ui::pages::PAGES
                .iter()
                .flat_map(|p| &bridge.css[p.route])
                .chain(&bridge.scripted_sheets)
                .chain(&bridge.member_sheets)
            {
                let css = std::fs::read_to_string(public.join(sheet.trim_start_matches('/')))
                    .map_err(|e| format!("{sheet}: {e}"))?;
                // `</style` in a sheet would end the element.
                bridge.inlined.insert(sheet.clone(), Sheet::read(css.replace("</style", "<\\/style")));
            }
            for script in [&bridge.prepaint.head, &bridge.prepaint.body, &bridge.prepaint.config] {
                bridge.named.read(script);
            }
            // The globe is put in the page at once.
            if let Some(planet) = &bridge.planet {
                let script = std::fs::read_to_string(public.join(planet.trim_start_matches('/')))
                    .map_err(|e| format!("{planet}: {e}"))?;
                bridge.named.read(&script);
            }
        }
        bridge.sheets = site_ui::pages::PAGES
            .iter()
            .filter_map(|page| page.sheet)
            .chain([site_ui::ground::SHEET])
            .map(|css| (css, shortened(css)))
            .collect();
        if let Some(games) = bridge.games.take() {
            site_ui::pages::games::provide(games);
        }
        if let Some(store) = bridge.store.take() {
            site_ui::pages::games_store::provide(store);
        }
        if let Some(tools) = bridge.tools.take() {
            site_ui::pages::tools::provide(tools);
        }
        // One for the life of the process: pages borrow their translations from it.
        site_ui::shell::cookie::ADS.store(bridge.ads, std::sync::atomic::Ordering::Relaxed);
        Ok(Box::leak(Box::new(bridge)))
    }

    pub fn share_cards(&self) -> Option<site_cards::Data> {
        self.share_cards.clone()
    }

    pub fn open_api(&self, more: Vec<Endpoint>) -> Result<Api, String> {
        let build = self.api.clone().ok_or("the build says nothing for it")?;
        let security = Security {
            enforced: self.csp.enforced.clone(),
            report_only: self.csp.report_only.clone(),
            reporting_endpoints: self.csp.reporting_endpoints.clone(),
        };
        Api::open_with(Build { prepaint: self.prepaint.config.clone(), ..build }, &security, more)
    }

    pub fn sheet(&self, css: &'static str) -> &str {
        self.sheets.get(css).map_or(css, String::as_str)
    }

    /// The share picture of a page that names none (`cardImageForPath`): the one made for its path, or one drawn from
    /// what its head says.
    pub fn card(&self, path: &str) -> String {
        let path = path.split('?').next().unwrap_or(path);
        let of_section = |card: &Card| match card.file.as_str() {
            "default" => format!("/images/og/default.png?v={}", self.card_version),
            file => format!("/api/og/section/{file}?v={}", card.version),
        };
        if let Some(card) = self.cards.get(path) {
            return of_section(card);
        }
        let above = path.rmatch_indices('/').filter(|(at, _)| *at > 0).find_map(|(at, _)| self.cards.get(&path[..at]));
        let plain = path.len() <= 300
            && path[1..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '@')
            && path[1..].bytes().all(|b| b.is_ascii_alphanumeric() || b"_./@-".contains(&b))
            && !path.contains("..");
        if plain {
            let version = above.map_or(&self.card_version, |card| &card.version);
            // `~` joins the parts, and `@` is the only other character that is escaped.
            return format!("/api/og/page/{}?v={version}", path[1..].replace('/', "~").replace('@', "%40"));
        }
        above.map_or_else(|| format!("/images/og/default.png?v={}", self.card_version), of_section)
    }

    pub fn locale(&'static self, code: &str) -> Locale {
        URL_LOCALES
            .into_iter()
            .find(|c| *c == code)
            .and_then(|code| {
                self.catalogs.get(code).map(|catalog| Locale::new(code, catalog).with_days(self.days.get(code)))
            })
            .unwrap_or(Locale::ENGLISH)
    }
}

#[cfg(test)]
pub fn for_tests() -> &'static Bridge {
    let css = site_ui::pages::PAGES.iter().map(|p| (p.route.to_owned(), vec!["/assets/site.css".to_owned()])).collect();
    let spanish = HashMap::from([
        ("seo".to_owned(), HashMap::from([("privacy-title".to_owned(), "Privacidad | RMH Studios".to_owned())])),
        ("pages".to_owned(), HashMap::from([("privacy-title".to_owned(), "Privacidad".to_owned())])),
    ]);
    Box::leak(Box::new(Bridge {
        site_sheet: "/assets/site.css".into(),
        latin_font: "/assets/font.woff2".into(),
        bold_font: "/assets/bold.woff2".into(),
        adaptive_fonts: Vec::new(),
        elections_fonts: Vec::new(),
        deadlock_fonts: Vec::new(),
        css_cookie: CssCookie { value: "rmh-css=v1".into(), script: "cookie()".into() },
        sheets: HashMap::default(),
        inlined: HashMap::from([("/assets/site.css".into(), Sheet::read("a{}.nowhere{}".into()))]),
        named: Names::default(),
        scripted_sheets: vec!["/assets/Altimeter.css".into()],
        member_sheets: vec!["/assets/AccountMenu.css".into()],
        css,
        route_fonts: HashMap::new(),
        prepaint: Prepaint { config: "{}".into(), head: "head()".into(), body: "body()".into() },
        json_ld: "[]".into(),
        speculation_rules: "{}".into(),
        view_transition_css: "@view-transition{navigation:auto}".into(),
        cards: HashMap::from([
            ("/".into(), Card { file: "default".into(), version: "v1".into() }),
            ("/news".into(), Card { file: "news".into(), version: "v2".into() }),
        ]),
        card_version: "v1".into(),
        csp: Csp {
            enforced: "frame-ancestors 'self'".into(),
            report_only: "default-src 'self'".into(),
            reporting_endpoints: "csp=\"/api/csp-report\"".into(),
            bare: "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'".into(),
        },
        ads: false,
        api: None,
        share_cards: None,
        hub: Some(Hub { url: "https://hub.test/".into(), protocol: "p1".into() }),
        idle: Some("/islands/idle.js".into()),
        planet: Some("/islands/planet.js".into()),
        ad: Some("/islands/ads.js".into()),
        refusals: HashMap::new(),
        catalogs: HashMap::from([("es".to_owned(), spanish)]),
        days: HashMap::new(),
        games: None,
        store: None,
        tools: None,
        data: HashMap::new(),
        data_answers: HashMap::new(),
    }))
}

#[cfg(test)]
mod tests {
    use super::shortened;

    #[test]
    fn a_sheet_loses_what_only_its_author_reads() {
        let css = "/* a */\n.a,\n.b > :is(h1, h2) {\n  content: \"/* b */  c\";\n  margin: 0 auto; /* d */\n}\n";
        assert_eq!(shortened(css), ".a,.b > :is(h1,h2){content: \"/* b */  c\";margin: 0 auto;}");
    }

    #[test]
    fn a_page_shows_the_picture_made_for_it_or_one_of_its_own() {
        let card = |path| super::for_tests().card(path);
        assert_eq!(card("/"), "/images/og/default.png?v=v1");
        assert_eq!(card("/news?category=World"), "/api/og/section/news?v=v2");
        assert_eq!(card("/news/a-story"), "/api/og/page/news~a-story?v=v2");
        assert_eq!(card("/privacy"), "/api/og/page/privacy?v=v1");
        assert_eq!(card("/news/caf%C3%A9"), "/api/og/section/news?v=v2");
    }
}
