//! `components/toolbox/{jwt,json-diff,user-agent,totp}`.

use crate::calc::toolbox::data::base32_decode;
use crate::icons::Icon;
use crate::pages::tool::*;

pub fn jwt(f: &mut Form) -> String {
    f.say("format", f.t.s("jwt-error-format", "A token has three parts separated by dots."));
    f.say("header", f.t.s("jwt-error-header", "The first part is not valid base64url JSON."));
    f.say("payload", f.t.s("jwt-error-payload", "The second part is not valid base64url JSON."));
    f.say("expired", f.t.s("jwt-expired", "Expired"));
    f.say("valid", f.t.s("jwt-valid", "Not expired"));
    f.say("not-yet", f.t.s("jwt-not-yet", "Not valid yet"));
    f.say("no-expiry", f.t.s("jwt-no-expiry", "No expiry set"));
    let summary = section(
        &f.s("jwt-summary", "Summary"),
        "",
        &format!(
            "<div>{}{}{}{}{}</div>",
            row(&f.s("jwt-alg", "Algorithm"), "alg", ""),
            row(&f.s("jwt-status", "Status"), "status", ""),
            when("exp", &row(&f.s("jwt-exp", "Expires"), "exp", "")),
            when("iat", &row(&f.s("jwt-iat", "Issued"), "iat", "")),
            when("nbf", &row(&f.s("jwt-nbf", "Not before"), "nbf", "")),
        ),
    );
    let note = format!(
        r#"<p class="t-meta">{}</p>"#,
        f.s("jwt-note", "This decodes the token in your browser. It cannot check the signature, so a readable token is not a trustworthy one.")
    );
    let parts = [
        area(f, "header", &f.s("jwt-header", "Header"), "", 5, "readonly", ""),
        area(f, "payload", &f.s("jwt-payload", "Payload"), "", 9, "readonly", ""),
    ]
    .concat();
    [
        section(
            "",
            "",
            &area(
                f,
                "text",
                &f.s("jwt-token", "Token"),
                "",
                5,
                r#"placeholder="eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...""#,
                "",
            ),
        ),
        error("error", ""),
        when("result", &[io(&summary, &parts), note].concat()),
    ]
    .concat()
}

pub fn json_diff(f: &mut Form) -> String {
    f.say("same", f.t.s("jsondiff-same", "No differences"));
    f.say_count("count", "jsondiff-count", "{{count}} difference", "{{count}} differences");
    f.say("added", f.t.s("jsondiff-added", "added"));
    f.say("removed", f.t.s("jsondiff-removed", "removed"));
    f.say("changed", f.t.s("jsondiff-changed", "changed"));
    let before = "{\n  \"name\": \"toolbox\",\n  \"tools\": [\"json\", \"csv\"],\n  \"version\": 1\n}";
    let after = "{\n  \"name\": \"toolbox\",\n  \"tools\": [\"json\", \"csv\", \"yaml\"],\n  \"version\": 2,\n  \"beta\": true\n}";
    let left = [
        area(f, "before", &f.s("jsondiff-before", "Before"), before, 9, "", ""),
        error("error-before", &f.s("jsondiff-error-before", "The first side is not valid JSON.")),
    ]
    .concat();
    let right = [
        area(f, "after", &f.s("jsondiff-after", "After"), after, 9, "", ""),
        error("error-after", &f.s("jsondiff-error-after", "The second side is not valid JSON.")),
    ]
    .concat();
    let result =
        r#"<section class="tl-part"><h2 class="t-label" data-o="count"></h2><ul data-o="changes"></ul></section>"#;
    [grid(2, &[section("", "", &left), section("", "", &right)].concat()), when("result", result)].concat()
}

pub fn user_agent(f: &mut Form) -> String {
    f.say("yes", f.t.s("ua-yes", "Yes"));
    f.say("no", f.t.s("ua-no", "No"));
    f.say("desktop", f.t.s("ua-desktop", "Desktop"));
    f.say("mobile", f.t.s("ua-mobile", "Phone"));
    f.say("tablet", f.t.s("ua-tablet", "Tablet"));
    f.say("bot", f.t.s("ua-bot", "Bot or crawler"));
    f.say("tv", f.t.s("ua-tv", "TV"));
    f.say("console", f.t.s("ua-console", "Game console"));
    let parsed = section(
        &f.s("ua-parsed", "What it says"),
        "",
        &format!(
            "<div>{}{}{}{}</div>",
            row(&f.s("ua-browser", "Browser"), "browser", ""),
            row(&f.s("ua-engine", "Engine"), "engine", ""),
            row(&f.s("ua-os", "System"), "os", ""),
            row(&f.s("ua-device", "Device"), "device", ""),
        ),
    );
    let yours: String = [
        ("screen", "ua-screen", "Screen"),
        ("viewport", "ua-viewport", "Window"),
        ("dpr", "ua-dpr", "Pixel ratio"),
        ("language", "ua-language", "Language"),
        ("timezone", "ua-timezone", "Time zone"),
        ("touch", "ua-touch", "Touch screen"),
        ("dark", "ua-dark", "Prefers dark mode"),
        ("motion", "ua-motion", "Prefers reduced motion"),
        ("cookies", "ua-cookies", "Cookies allowed"),
        ("online", "ua-online", "Online"),
    ]
    .iter()
    .map(|&(name, key, english)| row(&f.s(key, english), name, ""))
    .chain([when("cores", &row(&f.s("ua-cores", "Processor threads"), "cores", ""))])
    .collect();
    let typed = section("", "", &area(f, "text", &f.s("ua-input", "User-Agent string"), "", 4, "", ""));
    let yours =
        section(&f.s("ua-yours", "Your browser right now"), "", &format!(r#"<div class="tl-many">{yours}</div>"#));
    [io(&typed, &when("parsed", &parsed)), when("env", &yours)].concat()
}

pub fn totp(f: &mut Form) -> String {
    debug_assert!(base32_decode("JBSWY3DPEHPK3PXP").is_some());
    f.say("left", f.t.s("totp-left", "Changes in {{seconds}} s"));
    let plain = |list: &[&'static str]| list.iter().map(|d| (*d, (*d).to_owned())).collect::<Vec<_>>();
    let secret = [
        input("secret", &f.s("totp-secret", "Secret (Base32)"), "text", "JBSWY3DPEHPK3PXP", ""),
        format!(
            r#"<div class="tl-buttons">{}</div>"#,
            button("generate", &f.s("totp-generate", "New secret"), Some(Icon::RefreshCw), Look::Default, "")
        ),
        error("error", &f.s("totp-error", "A secret uses the letters A to Z and the digits 2 to 7.")),
        grid(
            3,
            &[
                select("digits", &f.s("totp-digits", "Digits"), "6", &plain(&["6", "7", "8"])),
                select("period", &f.s("totp-period", "Seconds per code"), "30", &plain(&["30", "60"])),
                select(
                    "algorithm",
                    &f.s("totp-algorithm", "Algorithm"),
                    "SHA-1",
                    &plain(&["SHA-1", "SHA-256", "SHA-512"]),
                ),
            ]
            .concat(),
        ),
    ]
    .concat();
    let code = format!(
        r#"<section class="tl-part tl-dial"><div class="flex min-h-9 items-center justify-center gap-2"><h2 class="t-label">{}</h2>{}</div><p class="tl-big" dir="ltr" data-o="code"></p><p class="t-meta" aria-live="off" data-o="left"></p></section>"#,
        f.s("totp-code", "Current code"),
        copy_button(f, "code")
    );
    let link = section(
        &f.s("totp-uri", "Authenticator link"),
        "",
        &[
            grid(
                2,
                &[
                    input("issuer", &f.s("totp-issuer", "Issuer"), "text", "", ""),
                    input("label", &f.s("totp-label", "Account"), "text", "", r#"placeholder="you@example.com""#),
                ]
                .concat(),
            ),
            row(r#"<bdi dir="ltr">otpauth://</bdi>"#, "uri", &copy_button(f, "uri")),
        ]
        .concat(),
    );
    let note = format!(
        r#"<p class="t-meta">{}</p>"#,
        f.s("totp-note", "Everything is computed in your browser. Still, treat a real account secret like a password and do not paste one you are not willing to expose.")
    );
    [io(&secret, &when("code", &code)), when("link", &link), note].concat()
}
