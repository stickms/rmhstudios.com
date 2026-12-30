//! The frame every page of this crate is drawn in: the ladder's own chrome
//! (`components/rmhladder/site/{Layout,AppFrame,RailMark}.tsx`, `nav.ts`). Its behaviour is `browser/shell.rs`.

use leptos::prelude::*;
use site_ui::Address;
use site_ui::dates::{Day, Moment};
use site_ui::i18n::{Locale, use_t};
use site_ui::icons::{Icon, icon};
use site_ui::link::Link;
use site_ui::viewer::Viewer;

/// The public front pages.
pub const FRONT: [&str; 3] = ["how-it-works", "rungs", "faq"];

fn is_front(path: &str) -> bool {
    let path = path.trim_end_matches('/');
    path == "/rmhladder" || path.strip_prefix("/rmhladder/").is_some_and(|rest| FRONT.contains(&rest))
}

/// Whether `path` is `to` or under it.
fn under(path: &str, to: &str) -> bool {
    path == to || path.strip_prefix(to).is_some_and(|rest| rest.starts_with('/'))
}

/// Which of the rail mark's seven rungs a page lights; 0 is none (`litRung`).
fn lit_rung(path: &str) -> u8 {
    let path = path.trim_end_matches('/');
    [
        ("/rmhladder/jobs", 1),
        ("/rmhladder/resume", 2),
        ("/rmhladder/settings", 2),
        ("/rmhladder/alerts", 3),
        ("/rmhladder/pipeline", 4),
        ("/rmhladder/referrals", 5),
        ("/rmhladder/insights", 6),
        ("/rmhladder/offers", 7),
    ]
    .iter()
    .find(|(to, _)| under(path, to))
    .map_or(0, |(_, rung)| *rung)
}

/// Where rung `n` is drawn; rung 1 is the foot.
fn rung_y(n: u8) -> f64 {
    25.0 - (f64::from(n) - 1.0) * 3.7
}

/// The rail mark: two rails and seven rungs, one of them lit.
pub fn rail(lit: u8) -> AnyView {
    view! {
        <svg class="lx-rail " viewBox="0 0 20 28" aria-hidden="true" focusable="false">
            <path class="lx-rail__side" d="M3.5 0.5V27.5M16.5 0.5V27.5"></path>
            {(1..=7)
                .map(|n| view! { <path class="lx-rail__rung" d=format!("M3.5 {}H16.5", rung_y(n))></path> })
                .collect_view()}
            {(lit > 0)
                .then(|| {
                    view! {
                        <path
                            class="lx-rail__rung lx-rail__rung--lit"
                            d=format!("M1.2 {}H18.8", rung_y(1))
                            style=format!("transform:translateY({}px)", rung_y(lit) - rung_y(1))
                        ></path>
                    }
                })}
        </svg>
    }
    .into_any()
}

fn brand(lit: u8) -> impl IntoView {
    view! {
        {rail(lit)}
        <span class="lx-brand__name">{use_t("c-rmhladder").s("brand", "RMH Ladder")}</span>
    }
}

/// `/login` with the way back.
pub fn login_href(back: &str) -> String {
    site_ui::address::href("/login", &[("callbackURL", Some(back))])
}

fn front_links() -> [(&'static str, &'static str); 4] {
    let t = use_t("c-rmhladder");
    [
        ("/rmhladder/how-it-works", t.s("nav.how", "How it works")),
        ("/rmhladder/rungs", t.s("nav.rungs", "The rungs")),
        ("/rmhladder/faq", t.s("nav.faq", "Questions")),
        ("/rmhladder/jobs", t.s("nav.jobs", "Browse jobs")),
    ]
}

#[derive(Clone, Copy)]
struct Tab {
    to: &'static str,
    label: &'static str,
    icon: Icon,
}

/// Everyone's tabs, then a member's, then an admin's (`nav.ts`, with `deskLabel`).
fn tabs(viewer: &Viewer) -> Vec<Tab> {
    let site = use_t("site");
    let tab = |to, label, icon| Tab { to, label, icon };
    let mut tabs = vec![tab("/rmhladder/jobs", site.s("ladder.nav.jobs", "Jobs"), Icon::BriefcaseBusiness)];
    if viewer.user.is_some() {
        tabs.extend([
            tab("/rmhladder/resume", site.s("ladder.nav.resume", "Resume"), Icon::FileText),
            tab("/rmhladder/referrals", site.s("ladder.nav.referrals", "Referrals"), Icon::Handshake),
            tab("/rmhladder/pipeline", site.s("ladder.nav.pipeline", "Pipeline"), Icon::GitPullRequestArrow),
            tab("/rmhladder/offers", use_t("ladder-offers").s("nav.offers", "Offers"), Icon::Scale),
            tab("/rmhladder/insights", use_t("ladder-insights").s("nav.insights", "Insights"), Icon::ChartColumn),
            tab("/rmhladder/alerts", site.s("ladder.nav.alerts", "Alerts"), Icon::Bell),
            tab("/rmhladder/settings", site.s("ladder.nav.settings", "Settings"), Icon::Settings),
        ]);
    }
    if viewer.user.as_ref().is_some_and(|user| user.is_admin) {
        tabs.extend([
            tab("/rmhladder/review", site.s("ladder.nav.review", "Review"), Icon::ShieldCheck),
            tab("/rmhladder/companies", site.s("ladder.nav.companies", "Companies"), Icon::Building2),
            tab("/rmhladder/health", site.s("ladder.nav.health", "Health"), Icon::Gauge),
        ]);
    }
    tabs
}

fn header(path: &str, viewer: &Viewer) -> impl IntoView + use<> {
    let t = use_t("c-rmhladder");
    let links = front_links();
    let current = |to: &str| under(path, to).then_some("page");
    let menu = t.s("nav.menu", "Menu");
    let lit = lit_rung(path);
    let desk = viewer.user.as_ref().map(|_| tabs(viewer));
    view! {
        <header class="lx-header">
            <div class="lx-header__inner">
                <Link to="/rmhladder" class="lx-brand">{brand(lit)}</Link>
                <nav class="lx-header__nav" aria-label=t.s("nav.label", "RMH Ladder")>
                    {links
                        .map(|(to, label)| view! { <Link to=to class="lx-header__link">{label}</Link> })
                        .collect_view()}
                </nav>
                <div class="lx-header__end">
                    {if viewer.user.is_some() {
                        view! {
                            <Link
                                to="/rmhladder/pipeline"
                                class="lx-btn lx-header__cta"
                                {..}
                                data-variant="primary"
                                data-size="sm"
                            >
                                {t.s("nav.desk", "Your pipeline")}
                            </Link>
                        }
                            .into_any()
                    } else {
                        view! {
                            <a
                                class="lx-btn lx-header__cta"
                                data-variant="primary"
                                data-size="sm"
                                href=login_href(path)
                            >
                                {t.s("nav.signIn", "Sign in")}
                            </a>
                        }
                            .into_any()
                    }}
                    <button
                        type="button"
                        class="lx-header__menu"
                        aria-haspopup="dialog"
                        aria-expanded="false"
                        data-lx-menu="open"
                    >
                        {icon(Icon::Menu, "")}
                        <span class="sr-only">{menu}</span>
                    </button>
                </div>
            </div>
            <dialog class="lx-menu" aria-label=menu>
                <div class="lx-menu__inner">
                    <div class="lx-menu__head">
                        <span class="lx-brand">{brand(0)}</span>
                        <button type="button" class="lx-header__menu" data-lx-menu="close">
                            {icon(Icon::X, "")}
                            <span class="sr-only">{t.s("nav.close", "Close the menu")}</span>
                        </button>
                    </div>
                    <nav class="lx-menu__nav" aria-label=menu>
                        <p class="lx-menu__group">{t.s("nav.groupFront", "The ladder")}</p>
                        <ul class="lx-menu__rungs">
                            <li>
                                <Link to="/rmhladder" class="lx-menu__link">
                                    {t.s("nav.home", "The front page")}
                                </Link>
                            </li>
                            {links
                                .map(|(to, label)| {
                                    view! {
                                        <li>
                                            <Link to=to class="lx-menu__link">{label}</Link>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                        {desk
                            .map(|desk| {
                                view! {
                                    <p class="lx-menu__group">{t.s("nav.groupDesk", "Your desk")}</p>
                                    <ul class="lx-menu__rungs lx-menu__desk">
                                        {desk
                                            .into_iter()
                                            .map(|tab| {
                                                view! {
                                                    <li>
                                                        <a
                                                            class="lx-menu__link lx-menu__link--small"
                                                            href=tab.to
                                                            aria-current=current(tab.to)
                                                        >
                                                            {icon(tab.icon, "")}
                                                            {tab.label}
                                                        </a>
                                                    </li>
                                                }
                                            })
                                            .collect_view()}
                                    </ul>
                                }
                            })}
                    </nav>
                </div>
            </dialog>
        </header>
    }
}

fn footer() -> impl IntoView {
    let t = use_t("c-rmhladder");
    view! {
        <footer class="lx-footer">
            <div class="lx-footer__inner">
                <div class="lx-footer__brand">
                    <span class="lx-brand">{brand(0)}</span>
                    <p class="lx-footer__run">
                        {t.s("footer.run", "Sources are read again at 11:00 and 23:00 UTC.")}
                    </p>
                </div>
                <nav class="lx-footer__col" aria-label=t.s("footer.frontLabel", "The ladder")>
                    <p class="lx-footer__head">{t.s("nav.groupFront", "The ladder")}</p>
                    <ul>
                        {front_links()
                            .map(|(to, label)| {
                                view! {
                                    <li>
                                        <Link to=to>{label}</Link>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </nav>
                <nav class="lx-footer__col" aria-label=t.s("footer.deskLabel", "Your desk")>
                    <p class="lx-footer__head">{t.s("nav.groupDesk", "Your desk")}</p>
                    <ul>
                        <li>
                            <Link to="/rmhladder/pipeline">{t.s("footer.pipeline", "Pipeline")}</Link>
                        </li>
                        <li>
                            <Link to="/rmhladder/resume">{t.s("footer.resume", "Resume review")}</Link>
                        </li>
                        <li>
                            <Link to="/rmhladder/offers">{t.s("footer.offers", "Compare offers")}</Link>
                        </li>
                        <li>
                            <Link to="/rmhladder/alerts">{t.s("footer.alerts", "Alerts")}</Link>
                        </li>
                    </ul>
                </nav>
                <div class="lx-footer__note">
                    <p>
                        {t
                            .s(
                                "footer.note",
                                "RMH Ladder reads public job boards and never applies on your behalf. A posting is listed only while its own page still shows it.",
                            )}
                    </p>
                    <p class="lx-footer__small">
                        <a href="/">{t.s("footer.studios", "← RMH Studios")}</a>
                        <span>{t.s("footer.copyright", "© 2026 RMH Studios")}</span>
                    </p>
                </div>
            </div>
        </footer>
    }
}

/// The working app's frame: the page's name (and the way back from a job), the reader's tabs, the page.
fn app_frame(path: &str, viewer: &Viewer, body: AnyView) -> AnyView {
    let t = use_t("c-rmhladder");
    let site = use_t("site");
    let tabs = tabs(viewer);
    let current = tabs.iter().copied().find(|tab| under(path, tab.to));
    let job_detail = path.strip_prefix("/rmhladder/jobs/").is_some_and(|rest| !rest.is_empty());
    let own =
        ["jobs", "pipeline", "offers", "referrals"].iter().any(|name| under(path, &["/rmhladder/", name].concat()));
    let title = if job_detail {
        t.s("ladder.jobDetails", "Job details")
    } else {
        current.map_or_else(|| t.s("brand", "RMH Ladder"), |tab| tab.label)
    };
    let strip = view! {
        <div class=if own { "lx-deskstrip" } else { "lx-app__bar" }>
            <div class=if own { "lx-deskstrip__inner" } else { "lx-app__bar-in" }>
                <nav aria-label=site.s("ladder.navigation", "RMH Ladder navigation") class="lx-tabs">
                    {tabs
                        .into_iter()
                        .map(|tab| {
                            let active = current.is_some_and(|c| c.to == tab.to);
                            view! {
                                <a
                                    aria-current=active.then_some("page")
                                    class=if active { "lx-tabs__tab is-active active" } else { "lx-tabs__tab" }
                                    href=tab.to
                                    data-status=active.then_some("active")
                                >
                                    {icon(tab.icon, "lx-tabs__icon")}
                                    <span>{tab.label}</span>
                                </a>
                            }
                        })
                        .collect_view()}
                </nav>
                {viewer
                    .user
                    .is_none()
                    .then(|| {
                        view! {
                            <a
                                class="lx-btn lx-app__signin"
                                data-variant="primary"
                                data-size="sm"
                                href=login_href(path)
                            >
                                {site.s("ladder.signIn", "Sign in to save jobs")}
                            </a>
                        }
                    })}
            </div>
        </div>
    };
    if own {
        return view! {
            <div class="lx-desk">
                {strip}
                {body}
            </div>
        }
        .into_any();
    }
    view! {
        <div class="lx-app">
            <div class="lx-app__cartouche">
                {job_detail
                    .then(|| {
                        view! {
                            <a href="/rmhladder/jobs" class="lx-app__back">
                                {icon(Icon::ArrowLeft, "lx-flip-rtl")}
                                {site.s("ladder.backToJobs", "Back to jobs")}
                            </a>
                        }
                    })}
                <h1 class="lx-app__title">{title}</h1>
            </div>
            {strip}
            <div class="lx-app__page rmhladder">{body}</div>
        </div>
    }
    .into_any()
}

/// `body` inside the frame. It reads the viewer and the address from the context.
pub fn frame(body: AnyView) -> AnyView {
    let path = expect_context::<StoredValue<Address>>().with_value(|address| address.path.clone());
    let viewer = expect_context::<StoredValue<Viewer>>().get_value();
    let t = use_t("c-rmhladder");
    let front = is_front(&path);
    let page = if front { body } else { app_frame(&path, &viewer, body) };
    view! {
        <div
            class="lx-root"
            data-surface=if front { "front" } else { "app" }
            data-lx=""
            data-cancel=t.s("kit.cancel", "Cancel")
            data-confirm=t.s("kit.confirm", "Confirm")
        >
            <a class="lx-skip" href="#lx-main">{t.s("skip", "Skip to content")}</a>
            {header(&path, &viewer)}
            <main id="lx-main" class="lx-main">{page}</main>
            {footer()}
        </div>
    }
    .into_any()
}

// Dates and relative times. The server writes UTC and English; `browser/shell.rs` writes them again with the browser's
// own `Intl`, in the reader's language.

/// `formatRelativeTime`: how far `at` is from `now`, as a count of the largest unit that fits (negative is past).
pub fn relative_parts(at: Moment, now: Moment) -> (i64, &'static str) {
    let seconds = ((at.ms() - now.ms()) as f64 / 1000.0 + 0.5).floor();
    for (unit, size) in
        [("year", 31_536_000.0), ("month", 2_592_000.0), ("day", 86_400.0), ("hour", 3_600.0), ("minute", 60.0)]
    {
        if seconds.abs() >= size {
            return ((seconds / size + 0.5).floor() as i64, unit);
        }
    }
    (seconds as i64, "second")
}

/// The same in English, as `Intl.RelativeTimeFormat` writes it with `numeric: 'auto'`.
pub fn relative_en(at: Moment, now: Moment) -> String {
    let (n, unit) = relative_parts(at, now);
    match (n, unit) {
        (0, "second") => "now".to_owned(),
        (0, "day") => "today".to_owned(),
        (0, unit) => format!("this {unit}"),
        (-1, "day") => "yesterday".to_owned(),
        (1, "day") => "tomorrow".to_owned(),
        (-1, unit @ ("year" | "month")) => format!("last {unit}"),
        (1, unit @ ("year" | "month")) => format!("next {unit}"),
        (n, unit) => {
            let count = n.unsigned_abs();
            let unit = if count == 1 { unit.to_owned() } else { format!("{unit}s") };
            if n < 0 { format!("{count} {unit} ago") } else { format!("in {count} {unit}") }
        }
    }
}

pub fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

/// `template` with its `{{when}}` said as how long from now `at` is. The browser says it again.
pub fn when(at: Moment, template: &str) -> impl IntoView + use<> {
    let said = if Locale::current().code == "en" { relative_en(at, now()) } else { at.day(Day::Medium) };
    let text = template.replace("{{when}}", &said);
    view! {
        <span data-lx-when=at.iso() data-lx-tpl=template.to_owned()>{text}</span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rungs_are_lit_and_placed_as_the_mark_does() {
        assert_eq!(lit_rung("/rmhladder/jobs/abc"), 1);
        assert_eq!(lit_rung("/rmhladder"), 0);
        assert_eq!(format!("{}", rung_y(4)), "13.899999999999999");
    }

    #[test]
    fn relative_times_as_intl_writes_them() {
        let now = Moment::read("2026-12-30T12:00:00.000Z").unwrap();
        let ago = |seconds: i64| relative_en(Moment::from_ms(now.ms() - seconds * 1000), now);
        assert_eq!([ago(0), ago(90), ago(7200)], ["now", "1 minute ago", "2 hours ago"]);
        assert_eq!([ago(86_400), ago(3 * 86_400), ago(40 * 86_400)], ["yesterday", "3 days ago", "last month"]);
    }
}
