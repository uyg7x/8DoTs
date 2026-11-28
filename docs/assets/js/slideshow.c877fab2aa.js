/* Home-only hero slideshow. Loaded with defer on the home page. */
(function () {
  'use strict';

  var root = document.querySelector('.hero-slideshow');
  if (!root) return;

  var slides = Array.prototype.slice.call(root.querySelectorAll('.slide'));
  var dots = Array.prototype.slice.call(root.querySelectorAll('.slide-dots button'));
  var prevBtn = root.querySelector('.slide-prev');
  var nextBtn = root.querySelector('.slide-next');
  if (slides.length < 2) return;

  var AUTO_INTERVAL = 7000;
  var reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
  var current = 0;
  var timer = null;

  function show(index) {
    current = (index + slides.length) % slides.length;
    slides.forEach(function (slide, i) {
      var active = i === current;
      slide.hidden = !active;
      slide.classList.toggle('is-active', active);
    });
    dots.forEach(function (dot, i) {
      if (i === current) {
        dot.setAttribute('aria-current', 'true');
      } else {
        dot.removeAttribute('aria-current');
      }
    });
  }

  function next() { show(current + 1); }
  function prev() { show(current - 1); }

  /* Equal-height slides: measure the tallest once and set it as min-height
     on the slides wrapper so the page does not jump between slides. */
  function equalizeHeight() {
    var maxHeight = 0;
    slides.forEach(function (slide) { slide.hidden = false; });
    slides.forEach(function (slide) {
      var h = slide.offsetHeight;
      if (h > maxHeight) maxHeight = h;
    });
    slides.forEach(function (slide, i) {
      slide.hidden = i !== current;
    });
    var wrapper = root.querySelector('.slides');
    if (wrapper && maxHeight > 0) {
      wrapper.style.minHeight = maxHeight + 'px';
    }
  }

  /* Auto-advance: paused on hover, focus, and hidden tabs; never steals focus. */
  function startAuto() {
    if (reducedMotion.matches || timer !== null || document.hidden) return;
    timer = window.setInterval(next, AUTO_INTERVAL);
  }
  function stopAuto() {
    if (timer !== null) {
      window.clearInterval(timer);
      timer = null;
    }
  }

  root.addEventListener('mouseenter', stopAuto);
  root.addEventListener('mouseleave', startAuto);
  root.addEventListener('focusin', stopAuto);
  root.addEventListener('focusout', startAuto);
  document.addEventListener('visibilitychange', function () {
    if (document.hidden) { stopAuto(); } else { startAuto(); }
  });
  if (typeof reducedMotion.addEventListener === 'function') {
    reducedMotion.addEventListener('change', function (event) {
      if (event.matches) { stopAuto(); } else { startAuto(); }
    });
  }

  /* Controls. Dots use aria-current; no focus is moved programmatically. */
  if (prevBtn) prevBtn.addEventListener('click', prev);
  if (nextBtn) nextBtn.addEventListener('click', next);
  dots.forEach(function (dot, i) {
    dot.addEventListener('click', function () { show(i); });
  });

  /* Left/Right arrows work when focus is anywhere inside the slideshow. */
  root.addEventListener('keydown', function (event) {
    if (event.key === 'ArrowLeft') {
      event.preventDefault();
      prev();
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      next();
    }
  });

  show(0);
  equalizeHeight();
  startAuto();
})();
