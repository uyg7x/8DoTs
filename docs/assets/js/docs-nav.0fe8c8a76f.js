(function () {
  'use strict';
  var sel = document.getElementById('docs-section-select');
  var docsPanel = document.getElementById('docs');
  if (!sel || !docsPanel) return;

  // Toggle body.docs-view-active so the header dropdown shows on mobile
  // only while the Docs view is open.
  var sync = function () {
    document.body.classList.toggle('docs-view-active', !docsPanel.hidden);
  };
  sync();
  new MutationObserver(sync).observe(docsPanel, { attributes: true, attributeFilter: ['hidden'] });

  sel.addEventListener('change', function () {
    var id = sel.value;
    if (!id) return;
    var target = document.getElementById(id);
    if (!target) return;
    var reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    target.scrollIntoView({ behavior: reduce ? 'auto' : 'smooth', block: 'start' });
  });
})();
