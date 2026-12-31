//! `/rmhcode` and `/rmhcode/auth` (`app/routes/rmhcode/`). The token panel is drawn here; `browser/shelf/rmhcode.rs`
//! is what it does, and draws it again from this page after a change.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::Page;
use site_ui::address::Address;
use site_ui::dates::Moment;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::pages::{Answers, Drawn, Head, Image, PAGE, drawn};
use site_ui::ui::{Size, Variant};
use site_ui::viewer::Viewer;

const TITLE: &str = "RMH Code | RMH Studios";
const DESCRIPTION: &str = "An AI coding assistant. Build with Claude and publish to User Builds.";
const AUTH_TITLE: &str = "RMH Code sign-in | RMH Studios";
const RELEASES: &str = "https://github.com/ka1kqi/rmhcode/releases";

pub const INDEX: Page = Page {
    path: "/rmhcode",
    route: "/rmhcode",
    title: TITLE,
    description: DESCRIPTION,
    script: true,
    bare: true,
    parts: &["odds_shelf_code"],
    member_asks: Some(|_| vec!["/api/rmhcode/auth/list".into()]),
    draw: index,
    ..PAGE
};

pub const AUTH: Page = Page {
    path: "/rmhcode/auth",
    route: "/rmhcode/auth",
    title: AUTH_TITLE,
    description: DESCRIPTION,
    script: true,
    bare: true,
    parts: &["odds_shelf_code"],
    member_asks: Some(|_| vec!["/api/auth/get-session".into()]),
    draw: auth,
    ..PAGE
};

fn member() -> bool {
    use_context::<StoredValue<Viewer>>().is_some_and(|viewer| viewer.with_value(|v| v.user.is_some()))
}

fn icon(icon: Icon, class: &'static str) -> impl IntoView {
    view! { <span class="contents" inner_html=markup(icon, class)></span> }
}

/// `CopyButton` in the corner of a block.
fn copy_button(value: String, label: &'static str, class: &str) -> impl IntoView + use<> {
    let base = Variant::Default.class(Size::IconSm);
    let class = if class.starts_with("absolute") {
        [base.strip_prefix("relative ").unwrap_or(base), " ", class].concat()
    } else {
        [base, " ", class].concat()
    };
    view! {
        <button
            data-slot="button"
            data-variant="default"
            data-size="icon-sm"
            class=class
            type="button"
            aria-label=label
            title=label
            data-copy=value
        >
            <span class="contents" data-mark inner_html=markup(Icon::Copy, "")></span>
            <span class="sr-only" role="status" aria-live="polite"></span>
        </button>
    }
}

fn code_block(code: &'static str) -> impl IntoView {
    let label = use_t("r-rmhcode").s("copy-command", "Copy command");
    view! {
        <div class="relative">
            <pre class="surface-field overflow-x-auto rounded-site-sm p-4 pr-14 font-mono text-sm text-site-text-muted">
                <code>{code}</code>
            </pre>
            {copy_button(code.to_owned(), label, "absolute top-3 right-3")}
        </div>
    }
}

fn section(title: &'static str, mark: Icon, tone: &'static str) -> impl IntoView {
    view! {
        <h2 class="text-lg font-semibold text-site-text mb-4 flex items-center gap-2">
            {icon(mark, tone)}
            {title}
        </h2>
    }
}

const ACCENT: &str = "w-5 h-5 text-site-accent";

fn install() -> impl IntoView {
    let t = use_t("r-rmhcode");
    let tab = |id: &'static str, label: &'static str, on: bool| {
        let base = "min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium transition-colors duration-(--m8) ease-(--m4-curve) pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-40 in-[.site-shell]:min-w-11 in-[.site-shell]:justify-center in-[.site-shell]:px-4";
        let rule = "relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-['']";
        let ink = if on { "text-site-text" } else { "text-site-text-muted hover:text-site-text" };
        let marked = if on { "after:opacity-100" } else { "after:opacity-0" };
        view! {
            <button
                id=["rmhcode-tab-", id].concat()
                type="button"
                role="tab"
                aria-selected=if on { "true" } else { "false" }
                tabindex=if on { "0" } else { "-1" }
                data-tab=id
                data-tab-active=if on { "true" } else { "false" }
                class=[base, " ", ink, " ", rule, " ", marked].concat()
            >
                <span class="liquid-tabs__label relative z-1">{label}</span>
            </button>
        }
    };
    let manual = |label: &'static str, which: &'static str| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                data-size="sm"
                class=Variant::Ghost.class(Size::Sm)
                data-manual=which
                aria-expanded="false"
            >
                <span class="contents" data-mark inner_html=markup(Icon::ChevronDown, "w-3.5 h-3.5")></span>
                {label}
            </button>
        }
    };
    let binaries = [
        ("Linux", "x64", "rmhcode-linux-x64"),
        ("Linux", "ARM64", "rmhcode-linux-arm64"),
        ("macOS", "x64 (Intel)", "rmhcode-macos-x64"),
        ("macOS", "ARM64 (Apple Silicon)", "rmhcode-macos-arm64"),
        ("Windows", "x64", "rmhcode-win-x64.exe"),
    ];
    let head = |words: &'static str| view! { <th class="text-start py-2.5 px-3 font-medium text-site-text text-xs">{words}</th> };
    view! {
        <div
            role="tablist"
            aria-label=t.s("install-method", "Install method")
            data-slot="liquid-tabs"
            data-tab-size="sm"
            data-tab-fit="content"
            data-tab-appearance="rule"
            data-fade-start="false"
            data-fade-end="false"
            class="relative w-full min-w-0 mb-4"
            style="--tab-i:0;--tab-n:3"
        >
            <span aria-hidden="true" data-tab-indicator="">
                <span data-tab-indicator-slice="start"></span>
                <span data-tab-indicator-slice="mid"></span>
                <span data-tab-indicator-slice="end"></span>
            </span>
            {tab("mac", t.s("tab-mac-linux", "macOS / Linux"), true)}
            {tab("windows", t.s("tab-windows", "Windows"), false)}
            {tab("binary", t.s("tab-binaries", "Standalone Binaries"), false)}
        </div>
        <div class="space-y-3" data-panel="mac">
            <p class="text-xs text-site-text-muted font-medium">{t.s("one-liner-recommended", "One-liner (recommended)")}</p>
            {code_block("curl -fsSL https://raw.githubusercontent.com/ka1kqi/rmhcode/main/install.sh | bash")}
            <p class="text-xs text-site-text-muted">
                {t.s("install-note-uninstall", "Note: may require an uninstall before reinstalling for updates.")}
            </p>
            {manual(t.s("manual-install", "Manual install"), "mac")}
            <div hidden data-shows="mac">
                {code_block(
                    "git clone https://github.com/ka1kqi/rmhcode.git ~/.rmhcode\ncd ~/.rmhcode && npm install\nln -s ~/.rmhcode/bin/rmhcode.mjs ~/.local/bin/rmhcode",
                )}
            </div>
        </div>
        <div class="space-y-4" data-panel="windows" hidden>
            <div>
                <p class="text-xs text-site-text-muted font-medium mb-2">{t.s("option-1-installer", "Option 1: Installer (.exe)")}</p>
                <a
                    href=RELEASES
                    target="_blank"
                    rel="noopener noreferrer"
                    class="inline-flex items-center gap-2 px-4 py-2 rounded-site-sm bg-site-bg-subtle border border-site-border text-site-accent text-sm font-medium hover:bg-site-bg-subtle transition-colors"
                >
                    {icon(Icon::Download, "w-4 h-4")}
                    " "
                    {t.s("download-from-github", "Download from GitHub Releases")}
                </a>
                <p class="text-xs text-site-text-muted mt-1.5">
                    {t.s("download-latest", "Download the latest")} " "
                    <code class="text-site-accent">"rmhcode-*-setup-x64.exe"</code>
                </p>
            </div>
            <div>
                <p class="text-xs text-site-text-muted font-medium mb-2">
                    {t.s("option-2-powershell", "Option 2: PowerShell one-liner")}
                </p>
                {code_block("irm https://raw.githubusercontent.com/ka1kqi/rmhcode/main/install.ps1 | iex")}
            </div>
            <div>
                {manual(t.s("option-3-manual", "Option 3: Manual install"), "windows")}
                <div class="mt-2 space-y-2" hidden data-shows="windows">
                    {code_block(
                        "git clone https://github.com/ka1kqi/rmhcode.git $env:USERPROFILE\\\\.rmhcode\ncd $env:USERPROFILE\\\\.rmhcode; npm install",
                    )}
                    <p class="text-xs text-site-text-muted">
                        {t.s("manual-win-path-note", "Then add")} " "
                        <code class="text-site-accent">"%USERPROFILE%\\.rmhcode\\bin"</code> " "
                        {t.s("manual-win-path-note-2", "to your PATH and create a")} " "
                        <code class="text-site-accent">"rmhcode.cmd"</code> " " {t.s("manual-win-wrapper", "wrapper.")}
                    </p>
                </div>
            </div>
        </div>
        <div class="space-y-3" data-panel="binary" hidden>
            <p class="text-sm text-site-text-muted">
                {t.s("binary-desc", "Pre-built binaries — no Node.js required. Download, make executable (")}
                <code class="text-site-accent">"chmod +x"</code>
                {t.s("binary-desc-2", " on Linux/macOS), and place in your PATH.")}
            </p>
            <div class="surface-field rounded-site-sm overflow-x-auto">
                <table class="w-full text-sm">
                    <thead>
                        <tr class="border-b border-site-border bg-site-surface-hover">
                            {head(t.s("col-platform", "Platform"))}
                            {head(t.s("col-arch", "Arch"))}
                            {head(t.s("col-binary", "Binary"))}
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-site-border">
                        {binaries
                            .map(|(platform, arch, binary)| {
                                view! {
                                    <tr>
                                        <td class="py-2 px-3 text-site-text-muted">{platform}</td>
                                        <td class="py-2 px-3 text-site-text-muted">{arch}</td>
                                        <td class="py-2 px-3">
                                            <a href=RELEASES target="_blank" rel="noopener noreferrer" class="font-mono text-site-accent hover:text-site-accent text-xs">
                                                {binary}
                                            </a>
                                        </td>
                                    </tr>
                                }
                            })
                            .collect_view()}
                    </tbody>
                </table>
            </div>
        </div>
    }
}

#[derive(Deserialize, Default)]
struct Tokens {
    tokens: Vec<Token>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Token {
    id: String,
    name: Option<String>,
    last_used_at: Option<String>,
    created_at: String,
    expires_at: String,
}

/// A date the browser writes again in the reader's own time zone; `{{date}}` in `line` is where it goes.
fn dated(line: &'static str, at: &str) -> impl IntoView + use<> {
    let day = at.split('T').next().unwrap_or(at).to_owned();
    view! { <span data-date=at.to_owned() data-line=line>{line.replace("{{date}}", &day)}</span> }
}

fn token_row(token: &Token, now: Moment) -> impl IntoView + use<> {
    let t = use_t("c-rmhcode");
    // `tokenExpiry`: a deadline of exactly now is expired, and seven days or less is soon.
    let left = Moment::read(&token.expires_at).map_or(0, |at| at.ms() - now.ms());
    let expired = left <= 0;
    let soon = !expired && left <= 7 * 86_400_000;
    let class = if expired {
        "flex items-center justify-between border-b border-site-border px-3 py-3 bg-site-danger/10 border-site-danger/30"
    } else {
        "flex items-center justify-between border-b border-site-border px-3 py-3"
    };
    let name = token.name.clone().filter(|name| !name.is_empty());
    let revoke = t.s("revoke-token-label", "Revoke token");
    let base = Variant::Ghost.class(Size::IconSm);
    view! {
        <div class=class data-token=token.id.clone()>
            <div class="min-w-0">
                <div class="flex items-center gap-2">
                    {icon(Icon::Key, "w-4 h-4 text-site-text-muted shrink-0")}
                    <span class="text-sm font-medium text-site-text truncate">
                        {name.unwrap_or_else(|| t.s("unnamed-token", "Unnamed token").to_owned())}
                    </span>
                    {expired
                        .then(|| {
                            view! { <span class="px-2 py-0.5 rounded-site-sm text-xs bg-site-danger/15 text-site-danger">{t.s("expired", "Expired")}</span> }
                        })}
                    {soon
                        .then(|| {
                            view! {
                    <span
                        data-slot="badge"
                        data-variant="warning"
                        class="inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-3 border-site-warning text-site-warning"
                    >
                        {icon(Icon::TriangleAlert, "")}
                        {t.s("expires-soon", "Expires soon")}
                    </span>
                            }
                        })}
                </div>
                <div class="flex items-center gap-3 mt-1 text-xs text-site-text-muted">
                    <span class="flex items-center gap-1">
                        {icon(Icon::Clock, "w-3 h-3")}
                        {dated(t.s("created-date", "Created {{date}}"), &token.created_at)}
                    </span>
                    {(!expired).then(|| dated(t.s("expires-date", "Expires {{date}}"), &token.expires_at))}
                    {token.last_used_at.as_ref().map(|at| dated(t.s("last-used-date", "Last used {{date}}"), at))}
                </div>
            </div>
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                data-size="icon-sm"
                class=[base, " shrink-0"].concat()
                aria-label=revoke
                title=revoke
                data-revoke
                inner_html=markup(Icon::Trash2, "")
            ></button>
        </div>
    }
}

fn generator(tokens: Tokens) -> impl IntoView {
    let t = use_t("c-rmhcode");
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    view! {
        <div class="space-y-6" data-odds-tokens>
            <div class="space-y-3">
                <div class="flex flex-wrap gap-3">
                    <input
                        aria-label=t.s("field-token-name", "Token name")
                        type="text"
                        placeholder=t.s("token-name-placeholder", "Token name (optional)")
                        class="min-w-0 flex-1 basis-48 px-3 py-2 surface-field rounded-site-sm text-site-text text-base sm:text-sm outline-none focus:border-site-text transition-colors"
                        maxlength="100"
                        data-token-name
                    />
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        data-size="default"
                        class=Variant::Default.class(Size::Default)
                        data-generate
                    >
                        {icon(Icon::Key, "w-4 h-4 me-2")}
                        {t.s("generate-token", "Generate Token")}
                    </button>
                </div>
                <div class="flex items-center gap-2 text-sm text-site-danger" role="alert" data-token-error style="display:none">
                    {icon(Icon::CircleAlert, "w-4 h-4")}
                    <span></span>
                </div>
            </div>
            <div data-new-token></div>
            <div data-token-list>
                <h3 class="text-sm font-medium text-site-text mb-3">{t.s("your-tokens", "Your Tokens")}</h3>
                {if tokens.tokens.is_empty() {
                    view! {
                        <p class="text-sm text-site-text-muted py-4 text-center border border-dashed border-site-border rounded-site-sm">
                            {t.s("no-active-tokens", "No active tokens. Generate one to get started.")}
                        </p>
                    }
                        .into_any()
                } else {
                    view! { <div class="space-y-2">{tokens.tokens.iter().map(|token| token_row(token, now)).collect_view()}</div> }.into_any()
                }}
            </div>
        </div>
    }
}

fn head_index() -> Head {
    Head {
        title: TITLE.into(),
        description: DESCRIPTION.into(),
        path: "/rmhcode".into(),
        image: Some(Image {
            url: "/api/og/app/rmhcode".into(),
            size: Some((1200, 630)),
            alt: Some("RMH Code on RMH Studios.".into()),
        }),
        json_ld: vec![json!({
            "@context": "https://schema.org",
            "@type": "BreadcrumbList",
            "itemListElement": [
                { "@type": "ListItem", "position": 1, "name": "Apps", "item": "https://rmhstudios.com/games" },
                { "@type": "ListItem", "position": 2, "name": "RMH Code", "item": "https://rmhstudios.com/rmhcode" },
            ],
        })],
        ..Head::default()
    }
}

fn index(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-rmhcode");
    let signed_in = member();
    let tokens = signed_in.then(|| answers.found::<Tokens>(0).unwrap_or_default());
    let features = [
        (
            Icon::Zap,
            t.s("feature-multi-provider-title", "Multi-Provider AI Coding"),
            t.s(
                "feature-multi-provider-desc",
                "Choose between Claude, OpenAI Codex, or Google Gemini as your coding backend.",
            ),
        ),
        (
            Icon::Boxes,
            t.s("feature-user-builds-title", "User Builds Showcase"),
            t.s("feature-user-builds-desc", "Publish your creations to the community showcase with a single command."),
        ),
        (
            Icon::Shield,
            t.s("feature-rmh-account-title", "RMH Account Integration"),
            t.s("feature-rmh-account-desc", "Sign in with your rmhstudios.com account via browser or token flow."),
        ),
        (
            Icon::GitBranch,
            t.s("feature-github-repo-title", "GitHub Auto-Repo"),
            t.s(
                "feature-github-repo-desc",
                "Create a GitHub repo, push code, and publish a build in one step with --create-repo.",
            ),
        ),
        (
            Icon::PanelsTopLeft,
            t.s("feature-tmux-title", "Tmux Workspace"),
            t.s(
                "feature-tmux-desc-v2",
                "Launch a 3-pane tmux session with RMH Code and a shell, auto-installing tmux if needed.",
            ),
        ),
        (
            Icon::Layers,
            t.s("feature-mcp-title", "MCP Integrations"),
            t.s("feature-mcp-desc", "Bundled DeepWiki and GitHub MCP servers for docs and repo interaction."),
        ),
    ];
    let providers = [
        ("Claude (default)", "--provider claude", "Included with RMH Code"),
        ("OpenAI Codex", "--provider codex", "npm install -g @openai/codex"),
        ("Google Gemini", "--provider gemini", "npm install -g @google/gemini-cli"),
    ];
    let commands = [
        ("rmhcode login", t.s("cmd-login-desc", "Authenticate with your RMH account (browser flow or --token)")),
        ("rmhcode whoami", t.s("cmd-whoami-desc", "Show current authenticated user")),
        ("rmhcode push-build", t.s("cmd-push-build-desc", "Publish a project to User Builds (interactive prompts)")),
        (
            "rmhcode push-build --create-repo",
            t.s("cmd-push-build-create-repo-desc", "Create a GitHub repo, push code, and publish in one step"),
        ),
        ("rmhcode edit-build <slug>", t.s("cmd-edit-build-desc", "Edit an existing build by its slug")),
        (
            "rmhcode list-builds",
            t.s("cmd-list-builds-desc", "Browse and manage your published builds (interactive menu)"),
        ),
        ("rmhcode logout", t.s("cmd-logout-desc", "Sign out and remove stored token")),
    ];
    let init = [
        t.s("init-item-project-name", "Project name (from package.json, Cargo.toml, pyproject.toml, etc.)"),
        t.s("init-item-tech-stack", "Tech stack detection (frameworks, databases, testing tools, styling)"),
        t.s("init-item-dir-structure", "Directory structure with auto-detected purposes"),
        t.s("init-item-conventions", "Conventions (linting, formatting, TypeScript config)"),
        t.s("init-item-common-tasks", "Common tasks (extracted from package.json scripts)"),
    ];
    let wide =
        |words: &'static str| view! { <th class="text-start py-2.5 px-4 font-medium text-site-text">{words}</th> };
    let mcp = |name: &'static str, words: &'static str| {
        view! {
            <div class="p-4 surface-field rounded-site-sm">
                <h3 class="font-semibold text-site-text mb-1">{name}</h3>
                <p class="text-sm text-site-text-muted">{words}</p>
            </div>
        }
    };
    let code = |words: &'static str| view! { <code class="text-site-accent">{words}</code> };
    let small = "text-xs text-site-text-muted font-medium mb-2";
    let view = view! {
        <div class="app-ground relative bg-site-bg" data-odds-code>
            <div class="absolute top-[calc(1rem+var(--safe-top))] left-[calc(1rem+var(--safe-left))] z-50">
                <a href="/games?kind=app" data-back>
                    <button data-slot="button" data-variant="default" data-size="sm" class=[&Variant::Default.class(Size::Sm).replace("text-sm ", ""), " text-xs sm:text-sm"].concat()>
                        {icon(Icon::ArrowLeft, "w-3 h-3 sm:w-4 sm:h-4")}
                        <span class="hidden sm:inline">{t.s("back-to-builds", "Back to Builds")}</span>
                    </button>
                </a>
            </div>
            <div class="relative overflow-hidden">
                <div class="absolute inset-0 bg-gradient-to-br from-site-bg-subtle via-transparent to-site-bg-subtle"></div>
                <div class="relative max-w-4xl mx-auto px-4 py-16 md:py-24">
                    <div class="text-center">
                        <div class="flex justify-center mb-8">
                            <div class="relative w-64 h-80 md:w-80 md:h-[28rem] overflow-hidden">
                                <img src="/images/games/rmhcode.webp" alt="RMH Code" class="object-cover w-full h-full" loading="lazy" />
                            </div>
                        </div>
                        <h1 class="text-4xl md:text-5xl font-bold text-site-text mb-4 font-display">
                            "rmh"<span class="text-site-accent">"code"</span>
                        </h1>
                        <p class="text-lg text-site-text-muted max-w-xl mx-auto mb-8">
                            {t.s("hero-description", "AI-powered coding assistant with RMH integrations. Build projects with Claude, Codex, or Gemini and publish to the User Builds showcase.")}
                        </p>
                        <div class="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-site-bg-subtle border border-site-border text-site-accent text-sm font-medium mb-8">
                            <span class="w-2 h-2 rounded-full bg-site-accent animate-pulse"></span>
                            "Beta"
                        </div>
                    </div>
                    <div class="max-w-2xl mx-auto rule-section">
                        <div>
                            <h2 class="text-lg font-semibold text-site-text mb-2 flex items-center gap-2">
                                {icon(Icon::Terminal, ACCENT)}
                                {t.s("installation", "Installation")}
                            </h2>
                            <p class="text-sm text-site-text-muted mb-4">
                                {t.s("install-requires", "Requires")} " " <span class="text-site-text font-medium">"Node.js >= 18"</span> " "
                                {t.s("install-requires-and", "and")} " " <span class="text-site-text font-medium">"npm"</span> ". "
                                <a href="https://github.com/ka1kqi/rmhcode" target="_blank" rel="noopener noreferrer" class="text-site-accent hover:text-site-accent inline-flex items-center gap-1">
                                    {t.s("view-on-github", "View on GitHub")} " " {icon(Icon::ExternalLink, "w-3 h-3")}
                                </a>
                            </p>
                            {install()}
                        </div>
                    </div>
                </div>
            </div>

            <div class="max-w-4xl mx-auto px-4 pt-12 pb-12">
                <div class="rule-section" data-rise>
                    <div>
                        <h2 class="text-lg font-semibold text-site-text mb-2 flex items-center gap-2">
                            {icon(Icon::Key, ACCENT)}
                            {t.s("cli-auth-title", "CLI Authentication")}
                        </h2>
                        <p class="text-sm text-site-text-muted mb-6">
                            {t.s("cli-auth-desc-v2", "Generate a token to link RMH Code with your RMH account, or use the browser login flow.")}
                        </p>
                        {match tokens {
                            Some(tokens) => generator(tokens).into_any(),
                            None => view! {
                                <div class="text-center py-8 border border-dashed border-site-border rounded-site-sm">
                                    <p class="text-site-text-muted mb-4">{t.s("sign-in-to-generate", "Sign in to generate a CLI token")}</p>
                                    <a href="/login">
                                        <button data-slot="button" data-variant="default" data-size="default" class=Variant::Default.class(Size::Default)>
                                            <span data-slot="button-label" class="contents">{t.s("sign-in", "Sign In")}</span>
                                        </button>
                                    </a>
                                </div>
                            }
                                .into_any(),
                        }}
                    </div>
                </div>

                <div class="rule-section" data-rise>
                    <h2 class="text-xl font-semibold text-site-text mb-6">{t.s("features-heading", "Features")}</h2>
                    <ul class="rule-cells" data-columns="3">
                        {features
                            .into_iter()
                            .enumerate()
                            .map(|(index, (mark, title, description))| {
                                view! {
                                    <li data-last-row=(index >= 3).then_some("")>
                                        {icon(mark, "w-6 h-6 text-site-accent mb-3")}
                                        <h3 class="font-semibold text-site-text mb-1">{title}</h3>
                                        <p class="text-sm text-site-text-muted">{description}</p>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </div>

                <div class="rule-section" data-rise>
                    <div>
                        {section(t.s("usage-heading", "Usage"), Icon::Terminal, ACCENT)}
                        {code_block("rmhcode              # launch with banner\nrmhcode --init       # generate a CLAUDE.md for your project\nrmhcode --tmux       # launch a 3-pane tmux workspace\nrmhcode --version    # show version\nrmhcode -p \"prompt\"  # print mode (no banner)\nrmhcode --no-banner  # suppress banner")}
                        <p class="text-sm text-site-text-muted mt-3">
                            {t.s("usage-banner-note", "Set")} " " <code class="text-site-accent text-xs">"RMHCODE_NO_BANNER=1"</code> " "
                            {t.s("usage-banner-note-2", "to always suppress the banner. All standard Claude Code arguments and flags work as normal.")}
                        </p>
                    </div>
                </div>

                <div class="rule-section" data-rise>
                    <div>
                        {section(t.s("ai-providers-heading", "AI Providers"), Icon::Globe, ACCENT)}
                        <p class="text-sm text-site-text-muted mb-4">
                            {t.s("ai-providers-desc-v2", "RMH Code supports multiple AI coding backends. By default, it uses Claude.")}
                        </p>
                        <div class="surface-field rounded-site-sm overflow-x-auto mb-4">
                            <table class="w-full text-sm">
                                <thead>
                                    <tr class="border-b border-site-border bg-site-surface-hover">
                                        {wide(t.s("col-provider", "Provider"))}
                                        {wide(t.s("col-flag", "Flag"))}
                                        {wide(t.s("col-requires", "Requires"))}
                                    </tr>
                                </thead>
                                <tbody class="divide-y divide-site-border">
                                    {providers
                                        .map(|(name, flag, requires)| {
                                            view! {
                                                <tr>
                                                    <td class="py-2.5 px-4 text-site-text-muted">{name}</td>
                                                    <td class="py-2.5 px-4 font-mono text-site-accent text-xs">{flag}</td>
                                                    <td class="py-2.5 px-4 font-mono text-site-text-muted text-xs">{requires}</td>
                                                </tr>
                                            }
                                        })
                                        .collect_view()}
                                </tbody>
                            </table>
                        </div>
                        {code_block("rmhcode                          # Use Claude (default)\nrmhcode --provider codex         # Use Codex\nrmhcode --provider gemini        # Use Gemini")}
                    </div>
                </div>

                <div class="rule-section" data-rise>
                    <div>
                        {section(t.s("rmh-builds-heading", "RMH Builds Integration"), Icon::Package, ACCENT)}
                        <p class="text-sm text-site-text-muted mb-6">
                            {t.s("rmh-builds-desc-prefix", "Publish and manage projects on the")} " "
                            <a href="/create/builds" class="text-site-accent hover:text-site-accent">{t.s("user-builds-link", "User Builds")}</a> " "
                            {t.s("rmh-builds-desc-suffix", "showcase directly from the terminal.")}
                        </p>
                        <div class="mb-6">
                            <h3 class="text-sm font-semibold text-site-text mb-2">{t.s("auth-subheading", "Authentication")}</h3>
                            <p class="text-sm text-site-text-muted mb-3">
                                {t.s("auth-subheading-desc", "Generate a token above, then use it with the CLI. Or use the browser-based flow:")}
                            </p>
                            {code_block("rmhcode login --token YOUR_TOKEN   # token flow\nrmhcode login                      # browser flow")}
                        </div>
                        <div class="mb-6">
                            <h3 class="text-sm font-semibold text-site-text mb-2">{t.s("auto-create-repo-heading", "Auto-create GitHub Repo")}</h3>
                            <p class="text-sm text-site-text-muted mb-3">
                                {t.s("auto-create-repo-desc-prefix", "Use")} " " {code("--create-repo")} " "
                                {t.s("auto-create-repo-desc-suffix", "to create a GitHub repository, push your code, and publish — all in one step:")}
                            </p>
                            {code_block("rmhcode push-build --create-repo")}
                            <p class="text-xs text-site-text-muted mt-2">
                                {t.s("github-pat-note", "Requires")} " " {code("GITHUB_PERSONAL_ACCESS_TOKEN")} " "
                                {t.s("github-pat-note-2", "in your environment with the")} " " {code("repo")} " " {t.s("github-pat-scope", "scope.")}
                            </p>
                        </div>
                        <div>
                            <h3 class="text-sm font-semibold text-site-text mb-2">{t.s("browsing-editing-heading", "Browsing & Editing Builds")}</h3>
                            {code_block("rmhcode list-builds              # interactive menu to browse your builds\nrmhcode edit-build my-project    # edit a build by its slug")}
                        </div>
                    </div>
                </div>

                <div class="rule-section" data-rise>
                    <div>
                        {section(t.s("tmux-heading", "Tmux Workspace"), Icon::PanelsTopLeft, ACCENT)}
                        <p class="text-sm text-site-text-muted mb-4">{t.s("tmux-desc", "Launch a ready-made 3-pane tmux session:")}</p>
                        <pre class="p-4 surface-field rounded-site-sm font-mono text-xs text-site-accent mb-4 overflow-x-auto">
                            "+──────────────+──────────────+\n|              |   rmhcode    |\n|   rmhcode    |   (top-R)    |\n|   (left)     +--------------+\n|              |   shell      |\n|              |   (bot-R)    |\n+──────────────+──────────────+"
                        </pre>
                        {code_block("rmhcode --tmux                    # launch workspace\nrmhcode --tmux --provider gemini  # all panes use Gemini")}
                    </div>
                </div>

                <div class="rule-section" data-rise>
                    <div>
                        {section(t.s("auto-generate-heading", "Auto-generate CLAUDE.md"), Icon::FileText, ACCENT)}
                        <p class="text-sm text-site-text-muted mb-4">
                            {t.s("auto-generate-desc-prefix", "Running")} " " {code("rmhcode --init")} " "
                            {t.s("auto-generate-desc-suffix", "in any project directory scans your codebase and generates a")} " " {code("CLAUDE.md")} " "
                            {t.s("auto-generate-desc-with", "file with:")}
                        </p>
                        <ul class="space-y-2 text-sm text-site-text-muted">
                            {init
                                .map(|item| {
                                    view! {
                                        <li class="flex items-start gap-2">{icon(Icon::Check, "w-4 h-4 text-site-accent mt-0.5 shrink-0")} {item}</li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                    </div>
                </div>

                <div class="rule-section" data-rise>
                    <div>
                        {section(t.s("mcp-heading", "MCP Integrations"), Icon::Layers, ACCENT)}
                        <p class="text-sm text-site-text-muted mb-4">
                            {t.s("mcp-desc-v2", "RMH Code comes with bundled MCP (Model Context Protocol) servers that are automatically configured during installation.")}
                        </p>
                        <div class="grid md:grid-cols-2 gap-4">
                            {mcp("DeepWiki", t.s("deepwiki-desc", "AI-powered documentation for any public GitHub repository."))}
                            {mcp("GitHub MCP", t.s("github-mcp-desc", "Interact with GitHub issues, pull requests, and repositories directly from the CLI."))}
                        </div>
                    </div>
                </div>

                <div class="rule-section" data-rise>
                    <h2 class="text-xl font-semibold text-site-text mb-6">{t.s("cli-commands-heading", "CLI Commands")}</h2>
                    <div class="overflow-x-auto">
                        <table class="w-full text-sm">
                            <thead>
                                <tr class="border-b border-site-border bg-site-surface-hover">
                                    <th class="text-start py-3 px-4 font-medium text-site-text">{t.s("col-command", "Command")}</th>
                                    <th class="text-start py-3 px-4 font-medium text-site-text">{t.s("col-description", "Description")}</th>
                                </tr>
                            </thead>
                            <tbody class="divide-y divide-site-border">
                                {commands
                                    .map(|(command, description)| {
                                        view! {
                                            <tr>
                                                <td class="py-3 px-4 font-mono text-site-accent text-xs sm:text-sm whitespace-nowrap">{command}</td>
                                                <td class="py-3 px-4 text-site-text-muted">{description}</td>
                                            </tr>
                                        }
                                    })
                                    .collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>

                <div data-rise>
                    <a href="/create/builds" class="row-hover rule-section block group">
                        <div>
                            <div class="flex items-center justify-between">
                                <div>
                                    <h2 class="text-lg font-semibold text-site-text mb-1 flex items-center gap-2">
                                        {icon(Icon::Boxes, ACCENT)}
                                        {t.s("browse-builds-heading", "Browse User Builds")}
                                    </h2>
                                    <p class="text-sm text-site-text-muted">
                                        {t.s("browse-builds-desc-v2", "Explore projects created by the community with RMH Code")}
                                    </p>
                                </div>
                                {icon(Icon::ExternalLink, "w-5 h-5 text-site-text-muted group-hover:text-site-accent transition-colors")}
                            </div>
                        </div>
                    </a>
                </div>

                <div class="rule-section" data-rise>
                    <div>
                        {section(t.s("uninstall-heading", "Uninstall"), Icon::Trash2, "w-5 h-5 text-site-text-muted")}
                        <div class="space-y-4">
                            <div><p class=small>{t.s("tab-mac-linux", "macOS / Linux")}</p>{code_block("rm -rf ~/.rmhcode ~/.local/bin/rmhcode")}</div>
                            <div>
                                <p class=small>{t.s("uninstall-windows-label", "Windows (PowerShell install)")}</p>
                                {code_block("Remove-Item -Recurse ~\\.rmhcode, ~\\.local\\bin\\rmhcode.*")}
                            </div>
                            <p class="text-xs text-site-text-muted">
                                {t.s("uninstall-windows-installer", "Windows installer: Use Add/Remove Programs or run the uninstaller from the Start Menu.")}
                            </p>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    };
    drawn(view).map(|drawn| drawn.with_head(head_index()))
}

fn auth_head() -> Head {
    Head {
        title: AUTH_TITLE.into(),
        description: DESCRIPTION.into(),
        path: "/rmhcode/auth".into(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }
}

const CARD: &str = "app-ground bg-site-bg flex items-center justify-center p-4";

fn centred(inside: AnyView) -> AnyView {
    view! {
        <div class=CARD>
            <div class="max-w-md w-full">
                <div class="text-center">{inside}</div>
            </div>
        </div>
    }
    .into_any()
}

fn link_button(to: String, label: &'static str, wide: bool) -> impl IntoView {
    let base = Variant::Default.class(Size::Default);
    view! {
        <a href=to>
            <button data-slot="button" data-variant="default" data-size="default" class=if wide { [base, " w-full"].concat() } else { base.to_owned() }>
                <span data-slot="button-label" class="contents">{label}</span>
            </button>
        </a>
    }
}

fn auth(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-rmhcode");
    let callback = address.query("callback").unwrap_or_default().to_owned();
    let session = address.query("session").unwrap_or_default().to_owned();
    let terminal = || {
        view! {
            <div class="p-4 rounded-site bg-site-bg-subtle border border-site-border">
                {icon(Icon::Terminal, "w-8 h-8 text-site-accent")}
            </div>
        }
    };
    let view = if !member() {
        let back = ["/rmhcode/auth?callback=", &site_ui::address::segment(&callback), "&session=", &session].concat();
        let login = ["/login?redirect=", &site_ui::address::segment(&back)].concat();
        centred(
            view! {
                <div class="flex justify-center mb-4">{terminal()}</div>
                <h1 class="text-xl font-semibold text-site-text mb-2">{t.s("sign-in-to-authorize-v2", "Sign in to authorize RMH Code")}</h1>
                <p class="text-sm text-site-text-muted mb-6">
                    {t.s("sign-in-description", "You need to sign in to your RMH account to authorize the CLI.")}
                </p>
                {link_button(login, t.s("sign-in-to-continue", "Sign In to Continue"), true)}
            }
            .into_any(),
        )
    } else if callback.is_empty() || session.is_empty() {
        centred(
            view! {
                {icon(Icon::X, "w-12 h-12 text-site-danger mx-auto mb-4")}
                <h1 class="text-xl font-semibold text-site-text mb-2">{t.s("invalid-auth-request", "Invalid Authorization Request")}</h1>
                <p class="text-sm text-site-text-muted mb-6">
                    {t.s("invalid-auth-request-description-v2", "This page should be opened from the RMH Code CLI. Missing required parameters.")}
                </p>
                {link_button("/rmhcode".to_owned(), t.s("go-to-rmhcode-v2", "Go to RMH Code"), false)}
            }
            .into_any(),
        )
    } else {
        let found: Value = answers.found(0)?;
        let said = |field: &str| found["user"][field].as_str().filter(|text| !text.is_empty()).map(str::to_owned);
        let name = said("name");
        let email = said("email").filter(|email| !email.trim().to_lowercase().ends_with(".placeholder.invalid"));
        let permission = |words: &'static str| {
            view! { <li class="flex items-center gap-2">{icon(Icon::Check, "w-4 h-4 text-site-success")} {words}</li> }
        };
        let button = [Variant::Default.class(Size::Default), " flex-1"].concat();
        let initial = name.as_deref().and_then(|name| name.chars().next()).unwrap_or('U').to_uppercase().to_string();
        view! {
            <div class=CARD data-odds-auth data-callback=callback data-session=session>
                <div class="max-w-md w-full">
                    <div>
                        <div class="flex items-center gap-4 mb-6">
                            {terminal()}
                            <div>
                                <h1 class="text-xl font-semibold text-site-text">{t.s("authorize-rmhcode-v2", "Authorize RMH Code")}</h1>
                                <p class="text-sm text-site-text-muted">{t.s("cli-requesting-access", "CLI is requesting access to your account")}</p>
                            </div>
                        </div>
                        <div class="p-4 surface-field rounded-site-sm mb-6">
                            <div class="flex items-center gap-3">
                                {match said("image") {
                                    Some(src) => view! {
                                        <img src=src alt=name.clone().unwrap_or_else(|| t.s("user", "User").to_owned()) class="w-10 h-10 rounded-full" />
                                    }
                                        .into_any(),
                                    None => view! {
                                        <div class="w-10 h-10 rounded-full bg-site-bg-subtle flex items-center justify-center text-site-accent font-bold">{initial}</div>
                                    }
                                        .into_any(),
                                }}
                                <div>
                                    <p class="font-medium text-site-text">{name}</p>
                                    {email.map(|email| view! { <p class="text-sm text-site-text-muted">{email}</p> })}
                                </div>
                            </div>
                        </div>
                        <div class="mb-6">
                            <h2 class="text-sm font-medium text-site-text mb-3 flex items-center gap-2">
                                {icon(Icon::Shield, "w-4 h-4 text-site-accent")}
                                {t.s("permissions-heading-v2", "This will allow RMH Code to:")}
                            </h2>
                            <ul class="space-y-2 text-sm text-site-text-muted">
                                {permission(t.s("perm-account-info", "Access your account information"))}
                                {permission(t.s("perm-user-builds", "Create and manage your User Builds"))}
                                {permission(t.s("perm-publish", "Publish projects on your behalf"))}
                            </ul>
                        </div>
                        <div class="flex gap-3" data-actions>
                            <button type="button" data-slot="button" data-variant="default" data-size="default" class=button.clone() data-deny>
                                <span data-slot="button-label" class="contents">{t.s("deny", "Deny")}</span>
                            </button>
                            // Off until the browser has read the callback: nothing is minted for one it does not allow.
                            <button type="button" data-slot="button" data-variant="default" data-size="default" class=button data-allow disabled>
                                <span data-slot="button-label" class="contents">{t.s("authorize", "Authorize")}</span>
                            </button>
                        </div>
                        <p class="text-xs text-site-text-muted text-center mt-4">
                            {t.s("token-expiry-notice", "Token expires in 30 days. You can revoke access anytime from your account settings.")}
                        </p>
                    </div>
                </div>
            </div>
        }
        .into_any()
    };
    drawn(view).map(|drawn| drawn.with_head(auth_head()))
}
