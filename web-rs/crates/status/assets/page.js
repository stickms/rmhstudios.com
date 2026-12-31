/* The page around the field: live refresh (it re-fetches the current URL and
   swaps the [data-live] regions and the field's data), what the field says when
   it is pointed at, scrolled or walked with the keys, sound, search, sort, fold,
   preferences and notifications. */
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
     rmhstudios.com hands its Globe setting across). The OS setting is not read. */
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
    if (Eye) Eye.recolour();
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
  function toggleTZ() { tzLocal = !tzLocal; set('tz', tzLocal ? 'local' : null); applyTZ(doc); if (Eye) Eye.say(); toast(tzLocal ? 'Showing local time' : 'Showing UTC'); }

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
        c.textContent = 'No answer. This is how it was at ' + issueText + '. Asking again in ' + human(nextAt - now) + '.';
        ind.textContent = '';
      } else {
        c.textContent = paused ? 'live updates paused' : 'next look in ' + human(nextAt - now);
        ind.textContent = paused ? 'Paused' : 'Live';
      }
    }
    if (live && !paused && now >= nextAt && !doc.hidden) refresh();
  }

  /* ── Favicon, title, notifications ─────────────────────────────────── */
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
    var changes = [];
    Object.keys(after).forEach(function (k) {
      if (before[k] && before[k].status !== after[k].status) changes.push(after[k].name + ' is ' + (LABEL[after[k].status] || after[k].status));
    });
    if (!changes.length) return;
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
  /* It breathes while it can see. Paused, or cut off, it holds its breath. */
  function held() { root.classList.toggle('is-held', paused || offline); }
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
        var ico = next.querySelector('link[data-favicon]'), mine = $('link[data-favicon]');
        if (ico && mine) mine.href = ico.getAttribute('href');
        if (Eye) Eye.take(next);
        var st = next.documentElement.getAttribute('data-status');
        if (st) root.setAttribute('data-status', st);
        afterSwap();
        var it = $('.issue b');
        if (it) issueText = it.textContent;
        announce(before, snapshot());
        lastUpdate = Date.now(); offline = false; failures = 0; held();
      })
      .catch(function () { offline = true; failures++; held(); nextAt = Date.now() + Math.min(5 * 60000, REFRESH * Math.pow(2, failures - 1)); })
      .then(function () { inflight = false; tick(); });
  }
  function togglePause() {
    paused = !paused; set('paused', paused ? '1' : null);
    if (!paused) nextAt = Date.now() + 1000;
    setPauseLabel(); held(); tick();
    toast(paused ? 'Live updates paused' : 'Live updates resumed');
  }
  doc.addEventListener('visibilitychange', function () {
    if (!doc.hidden && live && !paused && Date.now() - lastUpdate > REFRESH) refresh();
    else tick();
  });
  function afterSwap() {
    applyTZ(doc); applyView(); retitle();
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
    else if (t.hasAttribute('data-listen')) listen();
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
      case 'l': if ($('[data-listen]')) listen(); break;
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

  /* ── The field ─────────────────────────────────────────────────────── */
  var RING = 44; /* how far a reader scrolls to go one ring further back */
  var MARK = { '1': 'Nothing recorded', '2': 'Well', '3': 'Well', '4': 'In trouble', '5': 'Down', '6': 'Planned work' };
  var KIND = { check: 'Each mark is one check', hour: 'Each mark is an hour', day: 'Each mark is a day' };
  var Eye = (function () {
    var eye = $('.eye'), box = $('.eye__in'), host = $('[data-field]'), fovea = $('.fovea'), read = $('[data-read]');
    if (!host || !window.RMHField) return null;
    var F = window.RMHField(host, { still: still });
    var d = null, at = null, pinned = false, named = -1, s = 0;
    var say = $('.fovea__say'), who = $('.read__who'), big = $('.read__big'), line = $('.read__line');
    function clock(ms, day) {
      var o = day ? { day: 'numeric', month: 'long' } : { hour: '2-digit', minute: '2-digit' };
      if (!tzLocal) o.timeZone = 'UTC';
      try { return new Intl.DateTimeFormat('en-GB', o).format(new Date(ms)); } catch (e) { return ''; }
    }
    function zone() { return tzLocal ? '' : ' UTC'; }
    function take(from) {
      var el = from.querySelector('[data-field-data]');
      if (!el) return;
      try { d = JSON.parse(el.textContent); } catch (e) { return; }
      d.stride = d.n / d.arms; d.gap = d.stride > d.per ? 1 : 0;
      if (F) {
        var c = new Uint8Array(d.n * d.rows.length * 4), p = 0;
        for (var i = 0; i < d.rows.length; i++) {
          var b = bandOf(i);
          for (var j = 0; j < d.n; j++, p += 4) {
            c[p] = +d.rows[i][j]; c[p + 1] = 135; c[p + 3] = 255;
            if (!b) continue;
            /* A dot is as large as its answer was slow, against the service's own habit. */
            var x = value(b, i, j);
            if (x && x.ms >= 0) c[p + 1] = Math.max(0, Math.min(255, 135 + 51 * Math.log2(Math.max(x.ms, 0.5) / x.arm.ms)));
          }
        }
        F.data(d.n, d.rows.length, d.arms, c);
        if (from !== doc) F.pulse();
      }
      tune(); tell();
    }
    function bandOf(i) {
      var bs = d.bands || [];
      for (var b = 0; b < bs.length; b++) if (i >= bs[b].i && i < bs[b].i + bs[b].m) return { b: bs[b], n: b };
      return null;
    }
    function value(b, i, j) {
      var a = Math.floor(j / d.stride), k = j % d.stride - d.gap;
      if (k < 0 || !d.svc[a]) return null;
      var q = (i - b.b.i) * d.per + k, v = d.svc[a].v[b.n], o = { arm: d.svc[a], a: a, q: q, t: b.b.at - q * b.b.step };
      if (b.b.k === 'check') { o.ms = v[q]; } else { o.n = v[q * 3]; o.bad = v[q * 3 + 1]; o.ms = v[q * 3 + 2]; }
      return o;
    }
    /* The words for mark (i, j), or null where there is no mark. */
    function words(i, j) {
      if (!d || i < 0 || i >= d.rows.length) return null;
      var c = d.rows[i][j];
      if (c === '0' || c === undefined) return null;
      if (d.say) { var p = (d.say[i * d.n + j] || '').split('|'); return p.length === 3 ? { who: p[0], big: p[1], line: p[2] } : null; }
      var b = bandOf(i), x = b && value(b, i, j);
      if (!x) return null;
      var o = { who: x.arm.n, slug: x.arm.s, arm: x.a, big: MARK[c], line: '' };
      var ms = x.ms >= 0 ? x.ms + ' ms' : '';
      if (b.b.k === 'check') {
        if (c === '2' && ms) { o.big = ms; ms = ''; }
        o.line = clock(x.t) + zone() + (ms ? ', ' + ms : '') + ', ' + human(Date.now() - x.t) + ' ago';
        if (c === '1') o.line = human(Date.now() - x.t) + ' ago';
      } else {
        var when = b.b.k === 'hour' ? clock(x.t, true) + ', ' + clock(x.t) + ' to ' + clock(x.t + b.b.step) + zone() : clock(x.t, true);
        if (x.n) { var up = (x.n - x.bad) / x.n * 100; o.big = (up === 100 ? '100' : (Math.floor(up * 100) / 100).toFixed(2)) + '% up'; }
        o.line = when + (x.bad ? ', ' + x.bad + ' of ' + x.n + ' checks failed' : '') + (ms ? ', ' + ms : '');
      }
      return o;
    }
    function put(o) {
      if (!o) { read.hidden = true; say.classList.remove('is-away'); return; }
      who.textContent = '';
      if (o.slug && location.pathname !== '/services/' + o.slug) { var a = doc.createElement('a'); a.href = '/services/' + o.slug; a.textContent = o.who; who.appendChild(a); } else who.textContent = o.who;
      big.textContent = o.big; line.textContent = o.line;
      big.classList.toggle('is-long', o.big.length > 9);
      read.hidden = false; say.classList.add('is-away');
    }
    function tell() {
      if (!d) return;
      if (at) { var w = words(at.i, at.j); if (w) { put(w); return; } }
      if (named >= 0 && d.svc && d.svc[named]) {
        var x = d.svc[named], v = x.v[1] || [], n = 0, bad = 0;
        for (var q = 0; q < v.length; q += 3) { n += v[q]; bad += v[q + 1]; }
        put({ who: x.n, slug: x.s, big: x.w, line: n ? (Math.floor((n - bad) / n * 10000) / 100) + '% up over ' + Math.round(v.length / 3 * (d.bands[1].step / 3600000) / 24) + ' days' : 'Nothing recorded' });
        return;
      }
      var i = Math.round(s), b = s > 0.6 && bandOf(i) || (s > 0.6 && bandOf(i + 1));
      if (b) {
        var ring = Math.max(i, b.b.i), t = b.b.at - (ring - b.b.i) * d.per * b.b.step, well = 0;
        for (var a = 0; a < d.arms; a++) if (!/[45]/.test(d.rows[ring].slice(a * d.stride, (a + 1) * d.stride))) well++;
        put({ who: KIND[b.b.k], big: b.b.k === 'day' ? clock(t, true) : human(Date.now() - t) + ' ago', line: d.arms > 1 ? well + ' of ' + d.arms + ' were well' : '' });
        return;
      }
      put(null);
    }
    function set(i, j) {
      var w = i === null ? null : words(i, j);
      at = w ? { i: i, j: j } : null;
      if (F) { F.pick(at ? j : -1, at ? i : -1); F.light(at && d.arms > 1 ? w.arm : named >= 0 && d.arms > 1 ? named : -1); }
      tell();
    }
    function size() {
      if (F) F.size(box.clientWidth, box.clientHeight, fovea.offsetWidth / 2);
      scroll();
    }
    function scroll() {
      if (!eye.classList.contains('eye--time')) return;
      var run = eye.offsetHeight - box.offsetHeight, x = Math.max(0, Math.min(run, window.scrollY - eye.offsetTop)) / RING;
      if (x === s) return;
      s = x;
      if (F) F.to(s);
      if (at && !pinned) set(null); else tell();
    }
    function point(e) {
      var r = box.getBoundingClientRect();
      return F && F.hit(e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2);
    }
    host.addEventListener('pointermove', function (e) {
      if (e.pointerType !== 'mouse' || pinned) return;
      read.removeAttribute('aria-live');
      var h = point(e); if (h) set(h.i, h.j); else set(null);
    });
    host.addEventListener('pointerleave', function (e) { if (e.pointerType === 'mouse' && !pinned) set(null); });
    host.addEventListener('click', function (e) {
      var h = point(e), same = h && at && h.i === at.i && h.j === at.j;
      if (!h || (pinned && same) || !words(h.i, h.j)) { pinned = false; set(null); return; }
      pinned = true; set(h.i, h.j);
    });
    doc.addEventListener('click', function (e) { if (pinned && !eye.contains(e.target)) { pinned = false; set(null); } });
    host.tabIndex = 0;
    host.addEventListener('keydown', function (e) {
      var k = e.key, i = at ? at.i : Math.ceil(s), j = at ? at.j : d.gap, b;
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      if (k === 'Escape') { pinned = false; set(null); return; }
      if (k === 'Enter' && at) { var w = words(at.i, at.j); if (w && w.slug) location.href = '/services/' + w.slug; return; }
      if (!/^(Arrow|Home|End)/.test(k)) return;
      e.preventDefault(); read.setAttribute('aria-live', 'polite');
      if (at) {
        var a = Math.floor(j / d.stride), n = j % d.stride;
        if (k === 'ArrowUp' || k === 'ArrowDown') {
          if (d.arms > 1) j = ((a + (k === 'ArrowDown' ? 1 : d.arms - 1)) % d.arms) * d.stride + n;
          else i += k === 'ArrowDown' ? 1 : -1;
        } else if (k === 'Home') { i = 0; j = a * d.stride + d.gap; }
        else if (k === 'End') { i = d.rows.length - 1; j = a * d.stride + d.stride - 1; }
        else {
          /* Right is newer: time runs the way it is read. */
          n += (k === 'ArrowLeft') === (doc.dir !== 'rtl') ? 1 : -1;
          if (n >= d.stride) { n = d.gap; i++; } else if (n < d.gap) { n = d.stride - 1; i--; }
          j = a * d.stride + n;
          if (d.rows[i] && d.rows[i][j] === '0') i += (k === 'ArrowLeft') === (doc.dir !== 'rtl') ? 1 : -1;
        }
        if (i < 0 || i >= d.rows.length) return;
      }
      pinned = true; set(i, j);
      /* A mark outside the window is brought into it. */
      if (eye.classList.contains('eye--time')) {
        b = fovea.offsetWidth / 2 * Math.exp((i + 0.5 - s) * 0.8660254 * 2 * Math.PI / d.n);
        if (i < s || b > Math.min(box.clientWidth, box.clientHeight) / 2) window.scrollTo(0, eye.offsetTop + Math.max(0, i - 4) * RING);
      }
    });
    host.addEventListener('blur', function () { if (pinned) { pinned = false; set(null); } });
    var names = $('.eye__names');
    function name(e) {
      var a = e.target.closest && e.target.closest('.name'), k = a && (e.type === 'pointerover' || e.type === 'focusin') ? +a.getAttribute('data-arm') : -1;
      if (k === named) return;
      named = k; if (!pinned) at = null;
      if (F) { F.pick(-1, -1); F.light(named); }
      tell();
    }
    ['pointerover', 'pointerout', 'focusin', 'focusout'].forEach(function (t) { names.addEventListener(t, name); });
    /* ── Sound: each service holds a note of one harmonic series, so together
       they are a single chord. One in trouble beats against itself; one that
       is down is missing. ── */
    var ac = null, voices = [], out = null, HARM = [2, 3, 4, 5, 6, 8, 9, 10, 12];
    function tune() {
      if (!ac || !d.svc) return;
      voices.forEach(function (v) { v.g.gain.setTargetAtTime(0, ac.currentTime, 0.3); v.o.forEach(function (o) { o.stop(ac.currentTime + 2); }); });
      voices = d.svc.map(function (x, k) {
        var f = 55 * HARM[k % HARM.length] * (k < HARM.length ? 1 : 2), g = ac.createGain(), o = [];
        g.gain.value = 0; g.connect(out);
        [0, x.st === 'degraded' ? 6 : 0.35].forEach(function (by) { var w = ac.createOscillator(); w.frequency.value = f + by; w.connect(g); w.start(); o.push(w); });
        g.gain.setTargetAtTime(x.st === 'down' || x.st === 'unknown' ? 0 : (x.st === 'degraded' ? 0.5 : x.st === 'maintenance' ? 0.12 : 0.3) / Math.sqrt(k + 2) / Math.sqrt(d.svc.length), ac.currentTime, 0.8);
        return { g: g, o: o };
      });
    }
    function sound() {
      if (ac) { var old = ac; out.gain.setTargetAtTime(0, ac.currentTime, 0.2); setTimeout(function () { old.close(); }, 900); ac = null; voices = []; return false; }
      var C = window.AudioContext || window.webkitAudioContext;
      if (!C) return null;
      ac = new C(); out = ac.createGain(); out.gain.value = 0.5; out.connect(ac.destination); tune();
      return true;
    }
    if (window.ResizeObserver) new ResizeObserver(size).observe(box); else window.addEventListener('resize', size);
    window.addEventListener('scroll', scroll, { passive: true });
    if (window.matchMedia) { var mq = window.matchMedia('(prefers-color-scheme: dark)'); if (mq.addEventListener) mq.addEventListener('change', function () { if (F) F.recolour(); }); }
    take(doc); size();
    if (F && s === 0) F.open();
    return { take: take, say: tell, sound: sound, recolour: function () { if (F) F.recolour(); } };
  })();
  function listen() {
    var on = Eye && Eye.sound(), b = $('[data-listen]');
    if (on === null) { toast('This browser has no sound'); return; }
    b.setAttribute('aria-pressed', String(!!on)); b.textContent = on ? 'Listening' : 'Listen';
  }

  /* ── Boot ──────────────────────────────────────────────────────────── */
  applyTheme(get('theme') || 'auto');
  setRange(root.getAttribute('data-hist') === 'days' ? 'days' : 'hours');
  var sb = $('[data-still]'); if (sb) sb.setAttribute('aria-pressed', String(still()));
  var db = $('[data-density]');
  if (db) db.setAttribute('aria-pressed', String(root.getAttribute('data-density') === 'compact'));
  var nb = $('[data-notify]'); if (nb) nb.checked = notifyOn;
  if (get('filter') === 'issues' && issuesBox()) issuesBox().checked = true;
  var tt = $('.issue time'); if (tt) issueText = tt.textContent;
  setPauseLabel(); held();
  $$('.rail-scroll').forEach(function (el) { el.scrollLeft = el.scrollWidth; });
  afterSwap();
  focusHash();
  setInterval(tick, 1000);
})();
