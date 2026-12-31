/**
 * The ways in (/login, /reset-password, /oauth/consent, /account/connect) for a browser that cannot run the compiled
 * code: WebAssembly switched off, or a file of it lost on its way. It works the document `ui/src/pages/door.rs` draws,
 * as `ui/src/browser/door.rs` and `door_after.rs` do, and `pages.js` loads it only then. A change to what a way in
 * does is made in both.
 *
 * Left out: passkeys, the picture chosen at sign-up and the offer of two-step verification after it (it is in
 * Settings, Security).
 *
 * A password is read from its field when it is sent, goes in the body of a `POST` and nowhere else.
 */
(() => {
  const stage = document.querySelector(".sd-stage[data-plain]");
  if (!stage) return;

  /** The longest a request is waited for, ms. */
  const WAIT = 30000;
  const TURNSTILE =
    "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";

  const find = (selector) => stage.querySelector(selector);
  const all = (selector) => stage.querySelectorAll(selector);
  const data = (name) => stage.getAttribute(`data-${name}`) ?? "";
  const value = (selector) => find(selector)?.value ?? "";
  const flag = (element, name, on) => {
    if (on == null) element?.removeAttribute(name);
    else element?.setAttribute(name, on);
  };

  // ── Words ─────────────────────────────────────────────────────────────────────────────────────────────────────

  const lang = document.documentElement.lang || "en";
  let words = {};
  try {
    words = JSON.parse(
      document.getElementById("rmh-words")?.textContent ?? "{}",
    );
  } catch {
    // The page's own English, then.
  }
  const t = (space, key, english, given = {}) =>
    (words[space]?.[key] || english).replace(
      /\{\{(\w+)\}\}/g,
      (all, name) => given[name] ?? all,
    );
  const generic = () =>
    t("pages", "generic-error", "Something went wrong. Please try again.");

  // ── Where a reader may go ─────────────────────────────────────────────────────────────────────────────────────

  /** Only a path on this site (`safeInternalPath`, `lib/auth/redirect.ts`). */
  const safe = (raw) =>
    // eslint-disable-next-line no-control-regex -- a browser drops these, and "/\t//elsewhere" would be another site
    /^\/(?![/\\])/.test(raw) && !/[\u0000-\u001f\u007f]/.test(raw) ? raw : "/";
  const replace = (to) => location.replace(safe(to));
  /** The page of ours the reader came from, when the link named nowhere. */
  const cameFrom = () => {
    if (!stage.hasAttribute("data-referred")) return null;
    try {
      const from = new URL(document.referrer);
      const path = from.pathname + from.search;
      return from.origin === location.origin &&
        from.pathname !== "/login" &&
        safe(path) === path
        ? path
        : null;
    } catch {
      return null;
    }
  };

  // ── The site's API ────────────────────────────────────────────────────────────────────────────────────────────

  /** A refusal that carries one of the site's codes, in the page's language (`in_words`, `browser/api.rs`). */
  async function inWords(body) {
    const code = body.refusal ?? body.code;
    if (typeof code !== "string" || !/[a-z]/i.test(code)) return null;
    const given = (name) => body[name] ?? body.detail?.[name];
    const until = new Date(given("endsAt") ?? NaN);
    if (lang === "en" && Number.isNaN(until.getTime())) return null;
    const asked = new URLSearchParams({ lang, code, said: body.error ?? "" });
    for (const name of [
      "count",
      "max",
      "limit",
      "remaining",
      "minutes",
      "days",
    ]) {
      if (["string", "number"].includes(typeof given(name)))
        asked.set(name, given(name));
    }
    if (!Number.isNaN(until.getTime())) {
      asked.set(
        "endsAt",
        until.toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" }),
      );
    }
    try {
      const answer = await fetch(`/api/rs/refusal?${asked}`, {
        signal: AbortSignal.timeout(3000),
      });
      return answer.ok ? await answer.text() : null;
    } catch {
      return null;
    }
  }

  /** `{ ok, body }`, or `{ ok: false, code, message, lost }`. */
  async function ask(method, path, body, captcha) {
    const headers = {};
    if (body) headers["content-type"] = "application/json";
    if (captcha) headers["x-captcha-response"] = captcha;
    try {
      const signal = AbortSignal.timeout?.(WAIT);
      const answer = await fetch(path, {
        method,
        headers,
        body: body && JSON.stringify(body),
        signal,
      });
      let said = {};
      try {
        said = (await answer.json()) ?? {};
      } catch {
        // No body to speak of.
      }
      if (answer.ok) return { ok: true, body: said };
      const message =
        (method !== "GET" && (await inWords(said))) ||
        said.error ||
        said.message;
      return {
        ok: false,
        code: said.code ?? "",
        message: typeof message === "string" ? message : "",
      };
    } catch {
      return { ok: false, code: "", message: "", lost: true };
    }
  }
  const post = (path, body, captcha) => ask("POST", path, body, captcha);
  /** The server's words, or `otherwise`; the general sentence when there was no answer. */
  const wordsOf = (refused, otherwise = generic()) =>
    refused.lost ? generic() : refused.message || otherwise;

  // ── The stage ─────────────────────────────────────────────────────────────────────────────────────────────────

  /** Says what went wrong in `id`'s place, and marks the fields it describes. No message takes it back. */
  function complain(id, message = "") {
    const place = find(`#${id}`);
    if (!place) return;
    place.textContent = message;
    place.hidden = !message;
    for (const input of all(`[aria-describedby="${id}"]`))
      flag(input, "aria-invalid", message ? "true" : null);
  }

  function working(buttons, on) {
    for (const button of buttons) {
      if (!button) continue;
      button.disabled = on;
      flag(button, "aria-busy", on ? "true" : null);
    }
  }

  /** Every press that names what it does, and every form sent. A form never leaves by itself. */
  function hear(press, send) {
    stage.addEventListener("click", (event) => {
      const on = event.target.closest("[data-act]");
      if (on) press(on.dataset.act, on);
    });
    stage.addEventListener("submit", (event) => {
      event.preventDefault();
      const form = event.target.closest("[data-form]");
      if (form) send(form.dataset.form);
    });
  }

  /** Opens the buttons that were shut until a script came. */
  const wake = () => {
    for (const button of all("[data-wait]")) button.disabled = false;
  };

  // ── /login ────────────────────────────────────────────────────────────────────────────────────────────────────

  function login() {
    const back = cameFrom() ?? safe(data("back"));
    const key = stage.getAttribute("data-key");
    const here = `/login?callbackURL=${encodeURIComponent(back)}`;
    let busy = false;
    let trust = false;
    let signingUp = false;
    let address = "";
    /** By action: the check's token and its widget. */
    const checks = new Map();

    find("[data-act=passkey]")?.closest("div").remove();
    find(".sd-avatar")?.remove();

    const view = () => data("view");
    const up = () => data("mode") === "up";
    const spare = () => stage.hasAttribute("data-spare");
    const held = () => all("[data-is=start] button, button[type=submit]");
    const submit = () => find(`[data-is=${view()}] button[type=submit]`);
    const errorOf = () =>
      ({
        code: "sd-code-error",
        forgot: "sd-forgot-error",
        two: "sd-two-error",
      })[view()] ??
      (stage.hasAttribute("data-email") ? "sd-email-error" : "sd-start-error");
    const fail = (message) => complain(errorOf(), message);
    const failStart = () => {
      complain("sd-email-error");
      complain("sd-start-error");
    };

    /** Holds every way in while one is on its way. */
    function take(on) {
      if (busy) return false;
      busy = true;
      for (const button of held()) button.disabled = true;
      flag(on, "aria-busy", "true");
      return true;
    }
    function done() {
      busy = false;
      working(held(), false);
    }

    function show(name, focus) {
      for (const place of all("[data-error]")) complain(place.id);
      flag(stage, "data-view", name);
      if (focus) find(focus)?.focus();
    }

    /** Sends the reader on, and tells the other tabs as Better Auth does. */
    function enter() {
      const told = {
        event: "session",
        data: { trigger: "getSession" },
        timestamp: Math.floor(Date.now() / 1000),
      };
      try {
        localStorage.setItem("better-auth.message", JSON.stringify(told));
      } catch {
        // No storage: the other tabs find out by themselves.
      }
      location.href = back;
    }

    // ── Cloudflare's check ──

    function captcha(action) {
      if (!key || checks.has(action)) return;
      const host = find(`[data-captcha=${action}]`);
      if (!host) return;
      const check = {};
      checks.set(action, check);
      const draw = () => {
        const lost = () => {
          check.token = null;
        };
        check.widget = window.turnstile.render(host, {
          sitekey: key,
          action,
          appearance: "interaction-only",
          theme: document.documentElement.classList.contains("style-graphite")
            ? "dark"
            : "light",
          "refresh-expired": "auto",
          callback: (token) => {
            check.token = token;
          },
          "expired-callback": lost,
          "error-callback": lost,
        });
      };
      if (window.turnstile) return draw();
      let script = document.querySelector(`script[src="${TURNSTILE}"]`);
      if (!script) {
        script = document.createElement("script");
        script.src = TURNSTILE;
        script.async = true;
        document.head.append(script);
      }
      script.addEventListener("load", draw);
      // The next time the form is opened it is asked for again.
      script.addEventListener("error", () => {
        script.remove();
        checks.delete(action);
      });
    }
    /** The token, `''` where there is no check, or null while it has not finished, which is said. */
    function token(action) {
      if (!key) return "";
      const found = checks.get(action)?.token;
      if (found) return found;
      captcha(action);
      fail(
        t(
          "pages",
          "captcha-wait",
          "Checking your browser. Try again in a moment.",
        ),
      );
      return null;
    }
    /** A token works once. */
    function spent(action) {
      const check = checks.get(action);
      if (!check) return;
      check.token = null;
      if (check.widget !== undefined) window.turnstile?.reset(check.widget);
    }

    // ── What the forms do ──

    function awaitCode(email, afterSignUp) {
      const text = afterSignUp
        ? t(
            "pages",
            "code-sent-sign-up",
            "We sent a 6-digit code to {{email}}. Enter it to confirm your email and finish signing up.",
            { email },
          )
        : t(
            "pages",
            "code-sent-sign-in",
            "Confirm your email before you sign in. We sent a 6-digit code to {{email}}.",
            {
              email,
            },
          );
      find("[data-is=code] [data-sent]").textContent = text;
      signingUp = afterSignUp;
      address = email;
      find("#sd-code").value = "";
      show("code", "#sd-code");
    }

    function backupMode(on) {
      flag(stage, "data-spare", on ? "" : null);
      complain("sd-two-error");
      const input = find("#sd-two");
      if (!input) return;
      input.value = "";
      input.name = on ? "backup-code" : "otp";
      input.setAttribute("inputmode", on ? "text" : "numeric");
      input.setAttribute("autocomplete", on ? "off" : "one-time-code");
      input.setAttribute("maxlength", on ? "11" : "6");
    }

    async function credentials() {
      const signUp = up();
      const name = value("#sd-name");
      const email = value("#sd-email");
      const password = value("#sd-password");
      fail("");
      if (signUp && !name.trim())
        return fail(
          t("pages", "validation-display-name", "Enter a display name."),
        );
      if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) {
        return fail(
          t("pages", "validation-email", "Enter a valid email address."),
        );
      }
      if (password.length < 8) {
        return fail(
          t(
            "pages",
            "validation-password",
            "Password must be at least 8 characters.",
          ),
        );
      }
      const check = signUp ? token("sign-up") : "";
      if (check === null || !take(submit())) return;
      if (signUp) {
        const image = "/images/social/default_avatar.png";
        const body = { email, password, name, callbackURL: here, image };
        const said = await post("/api/auth/sign-up/email", body, check);
        spent("sign-up");
        done();
        if (!said.ok) return fail(wordsOf(said));
        // No session yet: the address has to be confirmed first.
        if (typeof said.body.token !== "string")
          return awaitCode(email.trim(), true);
        return enter();
      }
      const said = await post("/api/auth/sign-in/email", {
        email,
        password,
        callbackURL: here,
      });
      if (said.ok && said.body.twoFactorRedirect === true) {
        done();
        backupMode(false);
        return show("two", "#sd-two");
      }
      if (said.ok) return enter();
      done();
      // The server has just sent a fresh code (`sendOnSignIn`).
      if (said.code === "EMAIL_NOT_VERIFIED")
        return awaitCode(email.trim(), false);
      fail(wordsOf(said));
    }

    async function verifyCode() {
      const otp = value("#sd-code");
      if (!/^\d{6}$/.test(otp))
        return fail(
          t(
            "pages",
            "code-invalid-format",
            "Enter the 6-digit code from the email.",
          ),
        );
      if (!take(submit())) return;
      fail("");
      const said = await post("/api/auth/email-otp/verify-email", {
        email: address,
        otp,
      });
      if (said.ok) return enter();
      done();
      if (said.lost) return fail(generic());
      fail(
        ["OTP_EXPIRED", "TOO_MANY_ATTEMPTS"].includes(said.code)
          ? t("pages", "code-expired", "That code has expired. Send a new one.")
          : t(
              "pages",
              "code-wrong",
              "That code is not right. Check the email and try again.",
            ),
      );
    }

    async function sendReset() {
      const email = value("#sd-forgot-email").trim();
      fail("");
      if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
        return fail(
          t("pages", "validation-email", "Enter a valid email address."),
        );
      }
      const check = token("password-reset");
      if (check === null || !take(submit())) return;
      const body = { email, redirectTo: "/reset-password" };
      const said = await post("/api/auth/request-password-reset", body, check);
      spent("password-reset");
      done();
      if (!said.ok) return fail(wordsOf(said));
      // The same whether or not the address has an account.
      find("[data-is=sent] [data-sent]").textContent = t(
        "pages",
        "forgot-sent",
        "If {{email}} has an account, we sent it a link to choose a new password. The link expires in an hour.",
        { email },
      );
      show("sent");
    }

    async function verifyTwo() {
      const backup = spare();
      const typed = value("#sd-two");
      const code = backup ? typed.trim() : typed.replace(/\D/g, "").slice(0, 6);
      if (!backup && code.length !== 6) {
        return fail(
          t(
            "pages",
            "two-factor-code-format",
            "Enter the 6-digit code from your app.",
          ),
        );
      }
      if (backup && code.length < 10) {
        return fail(
          t(
            "pages",
            "two-factor-backup-format",
            "Enter one of your backup codes, like abcde-12345.",
          ),
        );
      }
      if (!take(submit())) return;
      fail("");
      const path = backup ? "verify-backup-code" : "verify-totp";
      const said = await post(`/api/auth/two-factor/${path}`, {
        code,
        trustDevice: trust,
      });
      if (said.ok) return enter();
      done();
      if (said.lost) return fail(generic());
      // The challenge is over (ten minutes, or five wrong codes): start again from the password.
      if (
        [
          "INVALID_TWO_FACTOR_COOKIE",
          "TOO_MANY_ATTEMPTS_REQUEST_NEW_CODE",
        ].includes(said.code)
      ) {
        find("#sd-password").value = "";
        find("#sd-two").value = "";
        show("start", "#sd-password");
        return fail(
          t(
            "pages",
            "two-factor-restart",
            "That sign-in timed out or had too many wrong codes. Sign in again.",
          ),
        );
      }
      if (said.code === "ACCOUNT_TEMPORARILY_LOCKED") {
        return fail(
          t(
            "pages",
            "two-factor-locked",
            "Too many wrong codes. Try again in 15 minutes.",
          ),
        );
      }
      fail(
        backup
          ? t(
              "pages",
              "two-factor-backup-wrong",
              "That backup code is not right, or it was already used.",
            )
          : t(
              "pages",
              "two-factor-sign-in-wrong",
              "That code is not right. Try the newest code in your app.",
            ),
      );
    }

    async function social(on) {
      const { provider } = on.dataset;
      if (!take(on)) return;
      failStart();
      // Email links and provider errors come back to this page; a new account is asked whether it has another.
      const body = {
        callbackURL: back,
        newUserCallbackURL: `/account/connect?next=${encodeURIComponent(back)}`,
        errorCallbackURL: here,
      };
      // Steam is OpenID 2.0, served by our own plugin (`lib/auth/steam.server.ts`).
      const steam = provider === "steam";
      if (!steam) body.provider = provider;
      const said = await post(
        `/api/auth/sign-in/${steam ? "steam" : "social"}`,
        body,
      );
      // It stays at work: the page is about to go.
      if (said.ok && typeof said.body.url === "string")
        return location.assign(said.body.url);
      done();
      fail(
        said.message ||
          t("pages", "social-error", "Could not start sign-in. Try again."),
      );
    }

    async function resend(on) {
      working([on], true);
      const body = { email: address, type: "email-verification" };
      const said = await post(
        "/api/auth/email-otp/send-verification-otp",
        body,
      );
      working([on], false);
      if (!said.ok) return fail(wordsOf(said));
      fail("");
      find("#sd-code").value = "";
    }

    const presses = {
      social,
      email() {
        flag(stage, "data-email", "");
        find("#sd-email")?.focus();
      },
      mode() {
        const signUp = !up();
        flag(stage, "data-mode", signUp ? "up" : "in");
        flag(stage, "data-email", signUp ? "" : null);
        failStart();
        // What a password manager is told the two fields are.
        flag(find("#sd-email"), "autocomplete", signUp ? "email" : "username");
        flag(
          find("#sd-password"),
          "autocomplete",
          signUp ? "new-password" : "current-password",
        );
        if (signUp) captcha("sign-up");
      },
      forgot() {
        find("#sd-forgot-email").value = value("#sd-email");
        show("forgot", "#sd-forgot-email");
        captcha("password-reset");
      },
      back() {
        if (view() === "code") {
          find("#sd-code").value = "";
          signingUp = false;
        } else if (view() === "two") {
          backupMode(false);
        } else {
          find("#sd-email").value = value("#sd-forgot-email");
        }
        done();
        show("start");
      },
      resend,
      trust(on) {
        trust = !trust;
        on.setAttribute("aria-checked", String(trust));
        for (const part of [on, on.firstElementChild]) {
          const other = part.getAttribute("data-other");
          part.setAttribute("data-other", part.getAttribute("class"));
          part.setAttribute("class", other);
        }
      },
      backup: () => backupMode(!spare()),
    };
    const forms = {
      email: credentials,
      code: verifyCode,
      forgot: sendReset,
      two: verifyTwo,
    };

    hear(
      (act, on) => presses[act]?.(on),
      (form) => void forms[form]?.(),
    );
    stage.addEventListener("input", ({ target }) => {
      if (target.id !== "sd-code" && (target.id !== "sd-two" || spare()))
        return;
      target.value = target.value.replace(/\D/g, "").slice(0, 6);
      // Six digits send themselves.
      if (target.value.length === 6)
        void (target.id === "sd-code" ? verifyCode() : verifyTwo());
    });
    /** Signed in from another tab, or back from a provider. */
    async function signedIn() {
      if (signingUp) return;
      const said = await ask("GET", "/api/auth/get-session");
      if (said.ok && said.body.user) location.href = back;
    }
    window.addEventListener("pageshow", (event) => {
      if (!event.persisted) return;
      done();
      void signedIn();
    });
    window.addEventListener("storage", (event) => {
      if (event.key === "better-auth.message") void signedIn();
    });
    wake();
  }

  // ── /reset-password ───────────────────────────────────────────────────────────────────────────────────────────

  function reset() {
    // The token is a bearer secret for the account: read once, kept here, and taken out of the address.
    const token = new URLSearchParams(location.search)
      .get("token")
      ?.slice(0, 512);
    if (location.search)
      history.replaceState(history.state, "", location.pathname);
    let atWork = false;
    hear(
      () => {},
      async () => {
        const password = value("#sd-new");
        complain("reset-error");
        if (password.length < 8) {
          return complain(
            "reset-error",
            t(
              "pages",
              "validation-password",
              "Password must be at least 8 characters.",
            ),
          );
        }
        if (password !== value("#sd-again")) {
          return complain(
            "reset-error",
            t("pages", "reset-mismatch", "The two passwords do not match."),
          );
        }
        if (!token || atWork) return;
        atWork = true;
        const button = find("button[type=submit]");
        working([button], true);
        const said = await post("/api/auth/reset-password", {
          newPassword: password,
          token,
        });
        if (said.ok) flag(stage, "data-view", "done");
        else if (said.code === "INVALID_TOKEN") {
          complain(
            "reset-error",
            t(
              "pages",
              "reset-link-expired",
              "This link has expired or was already used. Ask for a new one from the sign-in page.",
            ),
          );
        } else complain("reset-error", wordsOf(said));
        atWork = false;
        working([button], false);
      },
    );
    wake();
    if (data("view") === "form") find("#sd-new")?.focus();
  }

  // ── /oauth/consent ────────────────────────────────────────────────────────────────────────────────────────────

  function consent() {
    const query = data("query");
    if (!query) return;
    hear(
      async (act, pressed) => {
        if (act !== "answer") return;
        const buttons = all("[data-act=answer]");
        working(buttons, true);
        for (const button of buttons)
          if (button !== pressed) button.removeAttribute("aria-busy");
        flag(find("[data-error]"), "hidden", "");
        const accept = pressed.dataset.accept === "yes";
        const said = await post("/api/auth/oauth2/consent", {
          accept,
          oauth_query: query,
        });
        if (said.ok && typeof said.body.url === "string") {
          flag(find("[data-finished]"), "hidden", null);
          flag(find(".sd-pair"), "hidden", "");
          location.assign(said.body.url);
        } else {
          flag(find("[data-error]"), "hidden", null);
          working(buttons, false);
        }
      },
      () => {},
    );
    wake();
  }

  // ── /account/connect ──────────────────────────────────────────────────────────────────────────────────────────

  function connect() {
    const next = safe(data("next"));
    // "Continue" leaves no way back to this question.
    stage.addEventListener("click", (event) => {
      if (!event.target.closest("a[data-on]")) return;
      event.preventDefault();
      replace(next);
    });
    /** A line under the question, where the compiled page raises a toast. */
    const say = (role, text) => {
      let line = find("[data-line]");
      if (!line) {
        line = document.createElement("p");
        line.setAttribute("data-line", "");
        find("[data-is=ask]").append(line);
      }
      line.className = role === "alert" ? "sd-error" : "sd-words";
      line.setAttribute("role", role);
      line.textContent = text;
    };
    hear(
      async (act, pressed) => {
        if (!["start", "confirm", "cancel"].includes(act)) return;
        const buttons = all("button[data-act]");
        for (const button of buttons) button.disabled = true;
        pressed.setAttribute("aria-busy", "true");
        const said = await post(`/api/auth/account-merge/${act}`, {});
        if (act === "start") {
          // This new account is now signed out: sign in to the existing one and come back to confirm.
          if (said.ok)
            location.assign(
              `/login?callbackURL=${encodeURIComponent(data("here"))}`,
            );
          else {
            working(buttons, false);
            say(
              "alert",
              t("feed", "connect-start-failed", "Could not start. Try again."),
            );
          }
        } else if (act === "confirm" && said.ok) {
          const methods = data("methods") || (said.body.moved ?? []).join(", ");
          say(
            "status",
            t(
              "feed",
              "connect-done",
              "{{methods}} now signs in to this account.",
              { methods },
            ),
          );
          setTimeout(() => location.assign("/settings/security"), 2000);
        } else if (act === "confirm") {
          find("[data-said]").textContent =
            said.code === "SESSION_NOT_FRESH"
              ? t(
                  "feed",
                  "connect-stale",
                  "Sign in to this account again to confirm. The request was started before you signed in.",
                )
              : t(
                  "feed",
                  "connect-failed",
                  "The accounts could not be joined. Start again from the new account.",
                );
          flag(stage, "data-view", "failed");
        } else replace(next);
      },
      () => {},
    );
    wake();
  }

  // The cookie notice lies over the door (`browser/cookie.rs`).
  const notice = document.querySelector('[data-floating="cookie"]');
  notice?.addEventListener("click", (event) => {
    const choice = event.target.closest("[data-act]")?.dataset.act;
    if (choice !== "all" && choice !== "essential") return;
    notice.hidden = true;
    try {
      localStorage.setItem("rmh-cookie-consent", choice);
    } catch {
      // Asked again next time.
    }
  });

  const ways = {
    login,
    reset,
    consent,
    connect,
    forward: () => replace(cameFrom() ?? data("back")),
  };
  ways[data("stage")]?.();
})();
