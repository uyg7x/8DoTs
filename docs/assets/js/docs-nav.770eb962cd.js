(function () {
  'use strict';
  var sel = document.getElementById('docs-section-select');
  if (!sel) return;
  sel.addEventListener('change', function () {
    var id = sel.value;
    if (!id) return;
    var target = document.getElementById(id);
    if (!target) return;
    var reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    target.scrollIntoView({ behavior: reduce ? 'auto' : 'smooth', block: 'start' });
  });
})();
