    (() => {
      const clock = document.getElementById("site-clock");
      if (clock) {
        const updateClock = () => {
          const now = new Date();
          const time = [now.getHours(), now.getMinutes(), now.getSeconds()]
            .map((value) => String(value).padStart(2, "0"))
            .join(":");
          clock.dateTime = time;
          clock.textContent = time;
        };
        updateClock();
        window.setInterval(updateClock, 1000);
      }

      const links = Array.from(document.querySelectorAll("[data-view-link]"));
      const panels = Array.from(document.querySelectorAll("[data-view-panel]"));
      const validViews = new Set(panels.map((panel) => panel.dataset.viewPanel));

      const outputIntro = document.querySelector("[data-output-animation]");
      let outputIntroTimer = 0;
      function playOutputIntro() {
        if (!outputIntro) return;
        if (window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
        outputIntro.classList.remove("is-playing");
        void outputIntro.offsetWidth;
        outputIntro.classList.add("is-playing");
        window.clearTimeout(outputIntroTimer);
        outputIntroTimer = window.setTimeout(() => {
          outputIntro.classList.remove("is-playing");
        }, 3300);
      }

      function showView(name, updateHistory = true) {
        const view = validViews.has(name) ? name : "home";
        for (const panel of panels) panel.hidden = panel.dataset.viewPanel !== view;
        for (const link of links) {
          if (link.dataset.viewLink === view) link.setAttribute("aria-current", "page");
          else link.removeAttribute("aria-current");
        }
        if (updateHistory) history.replaceState(null, "", "#" + view);
        if (view === "output" && updateHistory) playOutputIntro();
        window.scrollTo({ top: 0, behavior: updateHistory ? "smooth" : "auto" });
      }

      for (const link of links) {
        link.addEventListener("click", (event) => {
          const view = link.dataset.viewLink;
          if (!view) return;
          event.preventDefault();
          if (link.dataset.scrollTarget) {
            showView(view, false);
            history.replaceState(null, "", "#" + view);
            requestAnimationFrame(() => {
              const target = document.getElementById(link.dataset.scrollTarget);
              if (target) {
                target.scrollIntoView({ behavior: "smooth", block: "start" });
                target.focus({ preventScroll: true });
              }
            });
          } else {
            showView(view);
          }
        });
      }
      const installTrigger = document.querySelector(".install-trigger");
      const installMenu = document.querySelector(".install-menu");
      if (installMenu && installTrigger) {
        installMenu.addEventListener("mouseenter", () => installTrigger.setAttribute("aria-expanded", "true"));
        installMenu.addEventListener("mouseleave", () => installTrigger.setAttribute("aria-expanded", "false"));
        installMenu.addEventListener("focusin", () => installTrigger.setAttribute("aria-expanded", "true"));
        installMenu.addEventListener("focusout", (event) => {
          if (!installMenu.contains(event.relatedTarget)) installTrigger.setAttribute("aria-expanded", "false");
        });
      }
      for (const link of document.querySelectorAll("[data-install-section]")) {
        link.addEventListener("click", (event) => {
          event.preventDefault();
          const target = document.getElementById(link.dataset.installSection);
          showView("install", false);
          history.replaceState(null, "", "#install");
          if (target) {
            target.scrollIntoView({ behavior: "smooth", block: "start" });
            target.focus({ preventScroll: true });
          }
        });
      }
      window.addEventListener("hashchange", () => {
        const hash = location.hash.slice(1);
        if (validViews.has(hash)) showView(hash, false);
      });
      showView(location.hash.slice(1), false);

      const testingDialog = document.getElementById("testing-dialog");
      const openTestingButton = document.querySelector("[data-open-testing-dialog]");
      const closeTestingButton = document.querySelector("[data-close-testing-dialog]");
      if (testingDialog && openTestingButton && closeTestingButton) {
        openTestingButton.addEventListener("click", () => testingDialog.showModal());
        closeTestingButton.addEventListener("click", () => testingDialog.close());
        testingDialog.addEventListener("click", (event) => {
          if (event.target === testingDialog) testingDialog.close();
        });
      }

      const outputPlatformButtons = Array.from(document.querySelectorAll("[data-output-platform]"));
      const outputPlatformPanels = Array.from(document.querySelectorAll("[data-output-panel]"));
      for (const button of outputPlatformButtons) {
        button.addEventListener("click", () => {
          const platform = button.dataset.outputPlatform;
          for (const candidate of outputPlatformButtons) {
            candidate.setAttribute("aria-pressed", String(candidate === button));
          }
          for (const panel of outputPlatformPanels) {
            panel.hidden = panel.dataset.outputPanel !== platform;
          }
        });
      }

      const outputSize = document.getElementById("output-size");
      const outputSizeValue = document.getElementById("output-size-value");
      const testingOutput = document.querySelector(".testing-output");
      if (outputSize && outputSizeValue && testingOutput) {
        const sizes = ["Compact", "Regular", "Comfortable"];
        const updateOutputSize = () => {
          const sizeIndex = Number(outputSize.value) - 1;
          testingOutput.style.setProperty("--testing-output-height", `${138 + sizeIndex * 40}px`);
          outputSizeValue.value = sizes[sizeIndex];
          outputSizeValue.textContent = sizes[sizeIndex];
        };
        outputSize.addEventListener("input", updateOutputSize);
        updateOutputSize();
      }

      for (const block of document.querySelectorAll("pre, .module-map")) {
        if (block.closest(".testing-output-card")) continue;
        let wrapper = block.closest(".code-wrap");
        if (!wrapper) {
          wrapper = document.createElement("div");
          wrapper.className = "code-wrap copy-wrap";
          block.parentNode.insertBefore(wrapper, block);
          wrapper.appendChild(block);
        }
        if (wrapper.querySelector(".copy-button")) continue;
        const button = document.createElement("button");
        button.type = "button";
        button.className = "copy-button";
        button.setAttribute("aria-label", "Copy code block");
        button.dataset.copy = block.textContent.trimEnd();
        button.textContent = "Copy";
        wrapper.appendChild(button);
      }
      const status = document.getElementById("copy-status");
      for (const button of document.querySelectorAll("[data-copy]")) {
        button.addEventListener("click", async () => {
          try {
            const value = button.dataset.copy;
            await navigator.clipboard.writeText(value);
            status.textContent = "Command copied.";
          } catch (_error) {
            status.textContent = "Clipboard access is unavailable. Select the command text to copy it.";
          }
        });
      }

      /* Home page: typewriter hero, count-up stats, scroll reveal, and terminal demo */
      const homePanel = document.getElementById("home");
      if (homePanel) {
        const prefersReducedMotion = Boolean(
          window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches
        );

        const typewriterEl = document.getElementById("home-typewriter");
        const typewriterPhrases = [
          "energy in joules",
          "power in watts",
          "thermal throttling",
          "refactor deltas",
          "battery drain",
          "CI regressions"
        ];
        if (typewriterEl) {
          if (prefersReducedMotion) {
            typewriterEl.textContent = typewriterPhrases[0];
          } else {
            let phraseIndex = 0;
            let charIndex = 0;
            let deleting = false;
            const typeStep = () => {
              const phrase = typewriterPhrases[phraseIndex];
              if (!deleting) {
                charIndex += 1;
                typewriterEl.textContent = phrase.slice(0, charIndex);
                if (charIndex >= phrase.length) {
                  deleting = true;
                  window.setTimeout(typeStep, 1700);
                  return;
                }
                window.setTimeout(typeStep, 55 + Math.random() * 45);
              } else {
                charIndex -= 1;
                typewriterEl.textContent = phrase.slice(0, charIndex);
                if (charIndex <= 0) {
                  deleting = false;
                  phraseIndex = (phraseIndex + 1) % typewriterPhrases.length;
                  window.setTimeout(typeStep, 340);
                  return;
                }
                window.setTimeout(typeStep, 28);
              }
            };
            window.setTimeout(typeStep, 900);
          }
        }

        const counters = Array.from(homePanel.querySelectorAll("[data-count]"));
        const runCounter = (el) => {
          if (el.dataset.counted === "true") return;
          el.dataset.counted = "true";
          const target = Number(el.dataset.count);
          if (!Number.isFinite(target)) return;
          if (prefersReducedMotion) {
            el.textContent = String(target);
            return;
          }
          const duration = 1100;
          const startTime = performance.now();
          const countStep = (now) => {
            const progress = Math.min((now - startTime) / duration, 1);
            const eased = 1 - Math.pow(1 - progress, 3);
            el.textContent = String(Math.round(target * eased));
            if (progress < 1) window.requestAnimationFrame(countStep);
            else el.textContent = String(target);
          };
          window.requestAnimationFrame(countStep);
        };

        const revealElements = Array.from(homePanel.querySelectorAll(".home-reveal"));
        if (!prefersReducedMotion && "IntersectionObserver" in window) {
          homePanel.classList.add("home-anim-ready");
          const revealObserver = new IntersectionObserver((entries, observer) => {
            for (const entry of entries) {
              if (!entry.isIntersecting) continue;
              entry.target.classList.add("is-visible");
              for (const counter of entry.target.querySelectorAll("[data-count]")) {
                runCounter(counter);
              }
              observer.unobserve(entry.target);
            }
          }, { threshold: 0.1, rootMargin: "0px 0px -6% 0px" });
          for (const element of revealElements) revealObserver.observe(element);
        } else {
          for (const element of revealElements) element.classList.add("is-visible");
          for (const counter of counters) {
            if (counter.dataset.count !== undefined) counter.textContent = counter.dataset.count;
          }
        }

      }

    })();

