package status

// themeBootJS runs in <head>, before first paint, so a pinned theme, density,
// history range or Still motion never flashes the default first, and so the controls that need
// a script are only shown when there is one (html.js). Storage can throw
// (private mode, blocked site data); a page that fails to render over a
// preference is worse than one that forgets it.
const themeBootJS = `(function () {
  try {
    var d = document.documentElement, s = window.localStorage;
    d.classList.add('js');
    var t = s.getItem('rmh-status:theme');
    if (t === 'light' || t === 'dark') d.setAttribute('data-theme', t);
    if (s.getItem('rmh-status:density') === 'compact') d.setAttribute('data-density', 'compact');
    if (s.getItem('rmh-status:range') === 'days') d.setAttribute('data-hist', 'days');
    var q = /[?&]motion=(still|moving)/.exec(location.search);
    if (q) s.setItem('rmh-status:motion', q[1]);
    var m = s.getItem('rmh-status:motion');
    if (m === 'still' || (m !== 'moving' && window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches)) d.setAttribute('data-motion', 'still');
  } catch (e) { document.documentElement.classList.add('js'); }
})();`

// enhanceJS only ENHANCES the server-rendered page: live refresh (it re-fetches
// the current URL and swaps the [data-live] regions), the re-issue animation,
// search/sort/fold, preferences and notifications. With scripting off the page
// is the whole page, refreshed by a meta tag. No canvas, no requestAnimationFrame
// and no tooltip engine: bars carry native titles.
const enhanceJS = `
(function () {
  'use strict';
  var doc = document, root = doc.documentElement;
  var P = 'rmh-status:';
  function get(k) { try { return window.localStorage.getItem(P + k); } catch (e) { return null; } }
  function set(k, v) { try { if (v == null) window.localStorage.removeItem(P + k); else window.localStorage.setItem(P + k, v); } catch (e) {} }
  function $(sel, ctx) { return (ctx || doc).querySelector(sel); }
  function $$(sel, ctx) { return Array.prototype.slice.call((ctx || doc).querySelectorAll(sel)); }
  /* Still is the reader's motion setting (html[data-motion='still']), set before
     paint by themeBootJS from rmh-status:motion, ?motion=still|moving (how
     rmhstudios.com hands its Globe setting across) or prefers-reduced-motion. */
  function still() { return root.getAttribute('data-motion') === 'still'; }

  /* ── Toast and copy ────────────────────────────────────────────────── */
  var toastEl = $('[data-toast]'), toastTimer = 0;
  function toast(msg) {
    if (!toastEl) return;
    toastEl.textContent = msg; toastEl.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { toastEl.hidden = true; }, 2600);
  }
  function copy(text, what) {
    function done() { toast((what || 'Copied') + ' to the clipboard'); }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(done, function () { toast('Copy failed'); });
      return;
    }
    var ta = doc.createElement('textarea');
    ta.value = text; ta.style.position = 'fixed'; ta.style.opacity = '0';
    doc.body.appendChild(ta); ta.select();
    try { doc.execCommand('copy'); done(); } catch (e) { toast('Copy failed'); }
    doc.body.removeChild(ta);
  }

  /* ── Day, Night, Auto ──────────────────────────────────────────────── */
  var THEMES = ['auto', 'light', 'dark'], TNAME = { auto: 'Auto', light: 'Day', dark: 'Night' };
  function applyTheme(t) {
    if (t === 'light' || t === 'dark') root.setAttribute('data-theme', t); else root.removeAttribute('data-theme');
    var b = $('[data-theme-btn]');
    if (b) { b.textContent = TNAME[t]; b.setAttribute('aria-label', 'Theme: ' + TNAME[t] + '. Change it.'); }
  }
  function cycleTheme() {
    var cur = get('theme') || 'auto';
    var next = THEMES[(THEMES.indexOf(cur) + 1) % THEMES.length];
    set('theme', next === 'auto' ? null : next);
    applyTheme(next);
    toast('Theme: ' + TNAME[next]);
  }

  /* ── UTC or local time ─────────────────────────────────────────────── */
  var tzLocal = get('tz') === 'local';
  var fmts = {};
  var FMT = {
    time: { hour: '2-digit', minute: '2-digit', second: '2-digit' },
    clock: { hour: '2-digit', minute: '2-digit', timeZoneName: 'short' },
    day: { day: 'numeric', month: 'short' },
    date: { day: 'numeric', month: 'short', year: 'numeric' },
    issue: { hour: '2-digit', minute: '2-digit', timeZoneName: 'short', day: 'numeric', month: 'long' },
    datetime: { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit', timeZoneName: 'short' }
  };
  function fmt(kind) {
    if (!fmts[kind]) { try { fmts[kind] = new Intl.DateTimeFormat(undefined, FMT[kind] || FMT.datetime); } catch (e) { fmts[kind] = null; } }
    return fmts[kind];
  }
  function applyTZ(ctx) {
    $$('time[data-ts]', ctx).forEach(function (el) {
      if (!el.hasAttribute('data-utc')) el.setAttribute('data-utc', el.textContent);
      if (tzLocal) {
        var f = fmt(el.getAttribute('data-fmt') || 'datetime');
        if (f) el.textContent = f.format(new Date(+el.getAttribute('data-ts')));
      } else el.textContent = el.getAttribute('data-utc');
    });
    var b = $('[data-tz]');
    if (b) b.textContent = tzLocal ? 'Local' : 'UTC';
  }
  function toggleTZ() { tzLocal = !tzLocal; set('tz', tzLocal ? 'local' : null); applyTZ(doc); toast(tzLocal ? 'Showing local time' : 'Showing UTC'); }

  /* ── Rows, range ───────────────────────────────────────────────────── */
  function setDensity(on) {
    if (on) root.setAttribute('data-density', 'compact'); else root.removeAttribute('data-density');
    set('density', on ? 'compact' : null);
    var b = $('[data-density]');
    if (b) b.setAttribute('aria-pressed', String(on));
  }
  function setStill(on) {
    if (on) root.setAttribute('data-motion', 'still'); else root.removeAttribute('data-motion');
    set('motion', on ? 'still' : 'moving');
    var b = $('[data-still]');
    if (b) b.setAttribute('aria-pressed', String(on));
  }
  function setRange(r) {
    if (r === 'days') root.setAttribute('data-hist', 'days'); else root.removeAttribute('data-hist');
    set('range', r === 'days' ? 'days' : null);
    var rb = $('#r-' + r);
    if (rb) rb.checked = true;
  }

  /* ── Search, sort, issues, fold ────────────────────────────────────── */
  var state = { q: '', sort: get('sort') || 'default' };
  var RANK = { down: 0, degraded: 1, maintenance: 2, unknown: 3, up: 4 };
  function applyView() {
    var cards = $$('#services li.svc'), shown = 0;
    var issues = $('#only-issues');
    cards.forEach(function (c, i) {
      if (!c.hasAttribute('data-idx')) c.setAttribute('data-idx', String(i));
      var hay = (c.getAttribute('data-name') || '') + ' ' + (c.getAttribute('data-group') || '').toLowerCase();
      var ok = !state.q || hay.indexOf(state.q) !== -1;
      if (ok) { c.removeAttribute('data-hidden'); if (!(issues && issues.checked && c.getAttribute('data-issue') !== 'true')) shown++; } else c.setAttribute('data-hidden', '');
    });
    $$('#services .tier').forEach(function (t) {
      var any = $$('li.svc:not([data-hidden])', t).length > 0;
      if (any) t.removeAttribute('data-hidden'); else t.setAttribute('data-hidden', '');
      var slug = t.getAttribute('data-tier'), folded = get('fold:' + slug) === '1';
      if (folded) t.setAttribute('data-collapsed', ''); else t.removeAttribute('data-collapsed');
      var tg = $('[data-collapse]', t);
      if (tg) { tg.setAttribute('aria-expanded', String(!folded)); tg.textContent = folded ? 'Unfold' : 'Fold'; }
      var list = $('.tier__list', t);
      if (!list) return;
      var items = $$('li.svc', list);
      items.sort(function (a, b) {
        var k = state.sort;
        if (k === 'name') return a.getAttribute('data-name').localeCompare(b.getAttribute('data-name'));
        if (k === 'uptime') return (+a.getAttribute('data-uptime')) - (+b.getAttribute('data-uptime'));
        if (k === 'latency') return (+b.getAttribute('data-latency')) - (+a.getAttribute('data-latency'));
        if (k === 'status') return (RANK[a.getAttribute('data-status')] || 0) - (RANK[b.getAttribute('data-status')] || 0);
        return (+a.getAttribute('data-idx')) - (+b.getAttribute('data-idx'));
      });
      items.forEach(function (it) { list.appendChild(it); });
    });
    var none = $('[data-no-results]');
    if (none) none.hidden = shown !== 0 || cards.length === 0;
    var sel = $('[data-sort]');
    if (sel) sel.value = state.sort;
  }

  /* ── Clocks: relative times, countdowns, the issue line ────────────── */
  function human(ms) {
    var s = Math.max(0, Math.round(ms / 1000));
    if (s < 60) return s + ' s';
    var m = Math.floor(s / 60);
    if (m < 60) return m + ' min';
    var h = Math.floor(m / 60);
    if (h < 24) return h + ' h ' + (m % 60) + ' m';
    return Math.floor(h / 24) + ' d ' + (h % 24) + ' h';
  }
  var live = !!$('[data-live]'), REFRESH = 30000;
  var lastUpdate = Date.now(), nextAt = Date.now() + REFRESH;
  var paused = get('paused') === '1', offline = false, failures = 0, inflight = false;
  var issueText = '';
  function tick() {
    if (doc.hidden) return; /* nothing ticks unseen; visibilitychange catches up */
    var now = Date.now();
    $$('[data-ago]').forEach(function (el) { el.textContent = human(now - (+el.getAttribute('data-ago'))) + ' ago'; });
    $$('[data-countdown]').forEach(function (el) {
      var left = +el.getAttribute('data-countdown') - now, p = el.getAttribute('data-prefix');
      el.textContent = left > 0 ? (p ? p + ' ' : '') + human(left) : 'now';
    });
    var c = $('[data-countdown-refresh]'), ind = $('[data-live-indicator]');
    if (c && ind) {
      if (!live) { c.textContent = ''; ind.textContent = ''; }
      else if (offline) {
        var t = $('.issue time'); issueText = t ? t.textContent : issueText;
        c.textContent = 'Offline. Showing the issue of ' + issueText + '. Retrying in ' + human(nextAt - now) + '.';
        ind.textContent = '';
      } else {
        c.textContent = paused ? 'live updates paused' : 'next issue in ' + human(nextAt - now);
        ind.textContent = paused ? 'Paused' : 'Live';
      }
    }
    if (live && !paused && now >= nextAt && !doc.hidden) refresh();
  }

  /* ── Favicon, title, notifications ─────────────────────────────────── */
  var FAV = {
    up: "<circle cx='12' cy='12' r='9' fill='none' stroke='#788590' stroke-width='3'/>",
    degraded: "<path d='M12 3a9 9 0 0 0 0 18z' fill='#788590'/><circle cx='12' cy='12' r='9' fill='none' stroke='#788590' stroke-width='3'/>",
    down: "<circle cx='12' cy='12' r='10' fill='#788590'/>",
    maintenance: "<circle cx='12' cy='12' r='9' fill='none' stroke='#788590' stroke-width='3'/><path d='M2 12h20' stroke='#788590' stroke-width='3.5'/>",
    unknown: "<circle cx='12' cy='12' r='9' fill='none' stroke='#788590' stroke-width='3' stroke-dasharray='3.6 2.6'/><path d='M6 18L18 6' stroke='#788590' stroke-width='3'/>"
  };
  function paintFavicon() {
    var link = $('link[data-favicon]');
    if (!link) return;
    var st = root.getAttribute('data-status') || 'unknown';
    link.href = 'data:image/svg+xml,' + encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>" + (FAV[st] || FAV.unknown) + '</svg>');
  }
  function retitle() {
    var h = $('.verdict__h1');
    if (!h) return;
    var n = $$('#services li.svc[data-issue="true"]').length;
    doc.title = (n ? '(' + n + ') ' : '') + h.textContent + ' — RMH Studios status';
  }
  var notifyOn = get('notify') === '1' && window.Notification && Notification.permission === 'granted';
  var LABEL = { up: 'operational', degraded: 'degraded', down: 'down', maintenance: 'in maintenance', unknown: 'unknown' };
  function snapshot() {
    var m = {};
    $$('#services li.svc').forEach(function (c) {
      m[c.getAttribute('data-svc')] = { status: c.getAttribute('data-status'), name: ($('.svc__name', c) || c).textContent.trim() };
    });
    return m;
  }
  function announce(before, after) {
    var changes = [], changed = [];
    Object.keys(after).forEach(function (k) {
      if (before[k] && before[k].status !== after[k].status) { changes.push(after[k].name + ' is ' + (LABEL[after[k].status] || after[k].status)); changed.push(k); }
    });
    if (!changes.length) return;
    /* The re-issue: a changed symbol fills in over 360 ms; under Still it is an instant swap. */
    if (!still()) changed.forEach(function (k) {
      $$('[data-svc="' + k + '"] .sym').forEach(function (s) { s.classList.add('reissue'); setTimeout(function () { s.classList.remove('reissue'); }, 400); });
    });
    toast(changes.join(' · '));
    if (notifyOn) { try { new Notification('RMH Studios status', { body: changes.join('\n'), tag: 'rmh-status' }); } catch (e) {} }
  }
  function toggleNotify(box) {
    if (!window.Notification) { toast('Notifications are not supported here'); if (box) box.checked = false; return; }
    if (notifyOn) { notifyOn = false; set('notify', null); toast('Notifications off'); return; }
    Notification.requestPermission().then(function (p) {
      notifyOn = p === 'granted'; set('notify', notifyOn ? '1' : null);
      if (box) box.checked = notifyOn;
      toast(notifyOn ? 'You will be told when a service changes state' : 'Notifications blocked');
    });
  }

  /* ── Live refresh ──────────────────────────────────────────────────── */
  function setPauseLabel() {
    var pb = $('[data-pause]');
    if (pb) { pb.setAttribute('aria-pressed', String(paused)); pb.textContent = paused ? 'Resume' : 'Pause'; }
  }
  function refresh() {
    if (!live || inflight) return;
    inflight = true;
    nextAt = Date.now() + REFRESH;
    var before = snapshot();
    fetch(window.location.pathname + window.location.search, { cache: 'no-store', headers: { 'Accept': 'text/html' } })
      .then(function (r) { if (!r.ok) throw new Error('HTTP ' + r.status); return r.text(); })
      .then(function (html) {
        var next = new DOMParser().parseFromString(html, 'text/html');
        $$('[data-live]').forEach(function (region) {
          var src = next.querySelector('[data-live="' + region.getAttribute('data-live') + '"]');
          if (src && src.innerHTML !== region.innerHTML) region.innerHTML = src.innerHTML;
        });
        var st = next.documentElement.getAttribute('data-status');
        if (st) root.setAttribute('data-status', st);
        var was = issueText;
        afterSwap();
        var it = $('.issue b');
        if (it && !still() && it.textContent !== was) { it.classList.add('reissue'); setTimeout(function () { it.classList.remove('reissue'); }, 400); }
        if (it) issueText = it.textContent;
        announce(before, snapshot());
        lastUpdate = Date.now(); offline = false; failures = 0;
      })
      .catch(function () { offline = true; failures++; nextAt = Date.now() + Math.min(5 * 60000, REFRESH * Math.pow(2, failures - 1)); })
      .then(function () { inflight = false; tick(); });
  }
  function togglePause() {
    paused = !paused; set('paused', paused ? '1' : null);
    if (!paused) nextAt = Date.now() + 1000;
    setPauseLabel(); tick();
    toast(paused ? 'Live updates paused' : 'Live updates resumed');
  }
  doc.addEventListener('visibilitychange', function () {
    if (!doc.hidden && live && !paused && Date.now() - lastUpdate > REFRESH) refresh();
    else tick();
  });
  function afterSwap() {
    applyTZ(doc); applyView(); retitle(); paintFavicon();
    $$('[data-dismiss]').forEach(function (b) {
      if (get('dismissed:' + b.getAttribute('data-dismiss')) === '1') { var n = b.closest('.note, .urgent'); if (n) n.setAttribute('data-hidden', ''); }
    });
    tick();
  }

  /* ── Events ────────────────────────────────────────────────────────── */
  function help() { var dlg = $('[data-help-dialog]'); if (dlg && dlg.showModal) dlg.showModal(); }
  function issuesBox() { return $('#only-issues'); }
  function setIssues(on) { var b = issuesBox(); if (b) { b.checked = on; set('filter', on ? 'issues' : null); applyView(); } }
  doc.addEventListener('click', function (e) {
    var t = e.target.closest ? e.target.closest('button, a') : null;
    if (!t) return;
    if (t.hasAttribute('data-theme-btn')) cycleTheme();
    else if (t.hasAttribute('data-tz')) toggleTZ();
    else if (t.hasAttribute('data-density')) setDensity(root.getAttribute('data-density') !== 'compact');
    else if (t.hasAttribute('data-still')) setStill(!still());
    else if (t.hasAttribute('data-refresh')) { refresh(); toast('Refreshing'); }
    else if (t.hasAttribute('data-pause')) togglePause();
    else if (t.hasAttribute('data-help')) help();
    else if (t.hasAttribute('data-clear-filters')) { state.q = ''; var s = $('[data-search]'); if (s) s.value = ''; setIssues(false); }
    else if (t.hasAttribute('data-collapse')) { var slug = t.getAttribute('data-collapse'); set('fold:' + slug, get('fold:' + slug) === '1' ? null : '1'); applyView(); }
    else if (t.hasAttribute('data-copy')) { var el = doc.getElementById(t.getAttribute('data-copy')); if (el) copy(el.textContent, 'Snippet copied'); }
    else if (t.hasAttribute('data-copy-url')) copy(window.location.href, 'Link copied');
    else if (t.hasAttribute('data-print')) window.print();
    else if (t.hasAttribute('data-dismiss')) { set('dismissed:' + t.getAttribute('data-dismiss'), '1'); var n = t.closest('.note, .urgent'); if (n) n.setAttribute('data-hidden', ''); }
  });
  doc.addEventListener('change', function (e) {
    var t = e.target;
    if (t.name === 'range') setRange(t.value);
    else if (t.id === 'only-issues') setIssues(t.checked);
    else if (t.hasAttribute && t.hasAttribute('data-notify')) toggleNotify(t);
    else if (t.hasAttribute && t.hasAttribute('data-sort')) { state.sort = t.value; set('sort', state.sort === 'default' ? null : state.sort); applyView(); }
  });
  var search = $('[data-search]');
  if (search) search.addEventListener('input', function () { state.q = search.value.trim().toLowerCase(); applyView(); });
  doc.addEventListener('keydown', function (e) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    var tag = (e.target && e.target.tagName) || '';
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || (e.target && e.target.isContentEditable)) {
      if (e.key === 'Escape' && e.target.blur) e.target.blur();
      return;
    }
    switch (e.key) {
      case '/': if (search) { e.preventDefault(); search.focus(); } break;
      case 'i': { var b = issuesBox(); if (b) setIssues(!b.checked); break; }
      case 'g': setRange(root.getAttribute('data-hist') === 'days' ? 'hours' : 'days'); break;
      case 'r': refresh(); toast('Refreshing'); break;
      case 'p': if (live) togglePause(); break;
      case 'z': toggleTZ(); break;
      case 't': cycleTheme(); break;
      case 'c': if ($('[data-density]')) setDensity(root.getAttribute('data-density') !== 'compact'); break;
      case 'm': setStill(!still()); break;
      case '?': help(); break;
    }
  });
  function focusHash() {
    var id = window.location.hash.slice(1);
    var el = id && doc.getElementById(id);
    if (!el || !el.classList.contains('svc')) return;
    el.setAttribute('data-flash', '');
    setTimeout(function () { el.removeAttribute('data-flash'); }, 2400);
  }
  window.addEventListener('hashchange', focusHash);

  /* ── Boot ──────────────────────────────────────────────────────────── */
  applyTheme(get('theme') || 'auto');
  setRange(root.getAttribute('data-hist') === 'days' ? 'days' : 'hours');
  var sb = $('[data-still]'); if (sb) sb.setAttribute('aria-pressed', String(still()));
  /* The arrival plays once: after it, swapped regions do not print in again. */
  setTimeout(function () { root.setAttribute('data-arrived', ''); }, 900);
  var db = $('[data-density]');
  if (db) db.setAttribute('aria-pressed', String(root.getAttribute('data-density') === 'compact'));
  var nb = $('[data-notify]'); if (nb) nb.checked = notifyOn;
  if (get('filter') === 'issues' && issuesBox()) issuesBox().checked = true;
  var tt = $('.issue time'); if (tt) issueText = tt.textContent;
  setPauseLabel();
  $$('.rail-scroll').forEach(function (el) { el.scrollLeft = el.scrollWidth; });
  afterSwap();
  focusHash();
  setInterval(tick, 1000);
})();
`
