/* Drag the window by the top bar or the logo (Linux). */
(function () {
  'use strict';
  if (!/Linux/.test(navigator.userAgent) || /Android/.test(navigator.userAgent)) return;
  document.addEventListener('mousedown', function (e) {
    var t = window.__TAURI_INTERNALS__;
    if (!t || e.button !== 0 || !e.target.closest) return;
    if (!e.target.closest('.top, .side .logo')) return;
    if (e.target.closest('a, button, input, .searchbox')) return;
    e.preventDefault();
    t.invoke('plugin:window|start_dragging').catch(function (err) { console.warn('[drag]', err); });
  });
})();
