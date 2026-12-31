(function () {
  'use strict';
  var me = document.currentScript;
  var origin = me ? new URL(me.src).origin : 'https://status.rmhstudios.com';
  var G = {
    up: '<circle cx="12" cy="12" r="8" fill="currentColor"/>',
    degraded: '<circle cx="12" cy="12" r="8.2" fill="none" stroke="currentColor" stroke-width="3.6"/>',
    down: '<path d="M12 4v16" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>',
    maintenance: '<path d="M4.5 12h15" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>',
    unknown: '<circle cx="12" cy="12" r="2.4" fill="currentColor"/>'
  };
  var STATE = { none: 'up', minor: 'degraded', major: 'down', critical: 'down', maintenance: 'maintenance' };
  var dark = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  var css = 'display:inline-flex;align-items:center;gap:8px;box-sizing:border-box;min-height:44px;padding:6px 14px;font:600 13px/1.3 system-ui,sans-serif;text-decoration:none;border-radius:22px;border:1px solid ' +
    (dark ? '#77798F;background:#16161D;color:#F2F3F8' : '#71748A;background:#ECEEF4;color:#14141C');
  function render(targets, data) {
    var st = STATE[data.status.indicator] || 'unknown';
    targets.forEach(function (el) {
      var a = el.firstChild;
      if (!a || a.tagName !== 'A') {
        el.textContent = '';
        a = document.createElement('a');
        a.href = origin + '/'; a.target = '_blank'; a.rel = 'noopener'; a.style.cssText = css;
        a.setAttribute('aria-live', 'polite');
        el.appendChild(a);
      }
      a.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">' + G[st] + '</svg>';
      a.appendChild(document.createTextNode(data.status.description));
    });
  }
  function run() {
    var targets = Array.prototype.slice.call(document.querySelectorAll('[data-rmh-status]'));
    if (!targets.length) {
      var holder = document.createElement('div');
      holder.style.cssText = 'position:fixed;inset-inline-end:16px;inset-block-end:16px;z-index:2147483000';
      document.body.appendChild(holder);
      targets = [holder];
    }
    function load() {
      if (document.hidden) return;
      fetch(origin + '/api/v2/status.json').then(function (r) { return r.json(); }).then(function (d) { render(targets, d); }).catch(function () {});
    }
    load();
    setInterval(load, 60000);
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', run); else run();
})();
