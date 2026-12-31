(function () {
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
    if (m === 'still') d.setAttribute('data-motion', 'still');
  } catch (e) { document.documentElement.classList.add('js'); }
})();