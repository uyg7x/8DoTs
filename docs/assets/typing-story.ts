(() => {
  type TypistKey = "a" | "b";
  type LastAction = "none" | "type" | "wrong" | "backspace";

  interface TypistSpec {
    key: TypistKey;
    makesMistakes: boolean;
    waitingText: string;
    typingText: string;
    mistakeText: string;
    correctingText: string;
    doneText: string;
  }

  interface Segment {
    kind: "type" | "wrong" | "backspace";
    index: number;
    start: number;
    end: number;
    mistakesBefore: number;
  }

  interface TypingState {
    clean: number;
    pendingWrong: string | null;
    rawTyped: number;
    mistakes: number;
    backspaces: number;
    lastAction: LastAction;
  }

  interface TypistRefs {
    spec: TypistSpec;
    segments: Segment[];
    lane: HTMLElement | null;
    typedEl: HTMLElement | null;
    statusEl: HTMLElement | null;
    progressBar: HTMLElement | null;
    progressValue: HTMLElement | null;
    fields: Record<string, HTMLElement | null>;
    gauges: Record<string, HTMLElement | null>;
  }

  const PARAGRAPH =
    "Two people type the same paragraph in sixty seconds. One types cleanly from the first key; the other makes mistakes, backspaces, and retypes. The clock shows the same finish time, but the work behind it is not the same.";
  const PARAGRAPH_LENGTH = PARAGRAPH.length;
  const RACE_SECONDS = 60;
  const RACE_DURATION_MS = 6500;
  const MISTAKE_GOAL = 12;
  const MISTAKE_PAUSE_SHARE = 0.022;
  const TYPO_CHARS = "xqzj";

  const mistakeIndices = new Set<number>();
  {
    let next = 12;
    for (let i = 0; i < PARAGRAPH_LENGTH && mistakeIndices.size < MISTAKE_GOAL; i++) {
      if (i >= next && /[a-z]/i.test(PARAGRAPH[i])) {
        mistakeIndices.add(i);
        next = i + 14;
      }
    }
  }
  const MISTAKE_TOTAL = mistakeIndices.size;
  const MAX_RAW_TYPED = PARAGRAPH_LENGTH + MISTAKE_TOTAL;

  const TYPIST_SPECS: Record<TypistKey, TypistSpec> = {
    a: {
      key: "a",
      makesMistakes: true,
      waitingText: "Waiting at keyboard",
      typingText: "Typing the paragraph",
      mistakeText: "Typo! Backspace and retype",
      correctingText: "Backspacing...",
      doneText: "01:00 — finished, 12 mistakes corrected"
    },
    b: {
      key: "b",
      makesMistakes: false,
      waitingText: "Waiting at keyboard",
      typingText: "Typing cleanly",
      mistakeText: "",
      correctingText: "",
      doneText: "01:00 — finished, clean first pass"
    }
  };

  const section = document.querySelector<HTMLElement>(".typing-story-section");
  if (!section) return;
  const sectionEl: HTMLElement = section;
  const stageEl = sectionEl.querySelector<HTMLElement>("[data-typing-story]");
  if (!stageEl) return;
  const clockEl = sectionEl.querySelector<HTMLElement>("[data-typing-clock]");
  const reportEl = sectionEl.querySelector<HTMLElement>("[data-typing-report]");
  const replayButton = sectionEl.querySelector<HTMLButtonElement>("[data-typing-replay]");
  const reduceMotion = Boolean(
    window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );

  const clamp01 = (value: number): number => Math.max(0, Math.min(1, value));
  const formatClock = (seconds: number): string => {
    const clamped = Math.max(0, Math.min(RACE_SECONDS, seconds));
    const minutes = Math.floor(clamped / 60);
    const secs = Math.floor(clamped % 60);
    return `${String(minutes).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  };
  const escapeHtml = (value: string): string =>
    value
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");

  const typoFor = (char: string, index: number): string => {
    const target = char.toLowerCase();
    for (let offset = 0; offset < TYPO_CHARS.length; offset++) {
      const candidate = TYPO_CHARS[(index + offset) % TYPO_CHARS.length];
      if (candidate !== target) return candidate;
    }
    return "x";
  };

  const buildSegments = (makesMistakes: boolean): Segment[] => {
    const segments: Segment[] = [];
    const pauseTotal = makesMistakes ? MISTAKE_TOTAL * MISTAKE_PAUSE_SHARE : 0;
    const charDuration = (1 - pauseTotal) / PARAGRAPH_LENGTH;
    let t = 0;
    let mistakesBefore = 0;
    for (let i = 0; i < PARAGRAPH_LENGTH; i++) {
      if (makesMistakes && mistakeIndices.has(i)) {
        const half = MISTAKE_PAUSE_SHARE / 2;
        segments.push({ kind: "wrong", index: i, start: t, end: t + half, mistakesBefore });
        t += half;
        segments.push({ kind: "backspace", index: i, start: t, end: t + half, mistakesBefore });
        t += half;
        mistakesBefore++;
      }
      segments.push({
        kind: "type",
        index: i,
        start: t,
        end: t + charDuration,
        mistakesBefore
      });
      t += charDuration;
    }
    return segments;
  };

  const buildRefs = (key: TypistKey): TypistRefs => {
    const spec = TYPIST_SPECS[key];
    const fields: Record<string, HTMLElement | null> = {};
    const gauges: Record<string, HTMLElement | null> = {};
    for (const name of ["time", "progress", "raw", "mistakes", "backspaces", "accuracy"]) {
      fields[name] = sectionEl.querySelector<HTMLElement>(`[data-typing-spec="${key}-${name}"]`);
    }
    for (const name of ["raw", "mistakes", "accuracy"]) {
      gauges[name] = sectionEl.querySelector<HTMLElement>(`[data-typing-gauge="${key}-${name}"]`);
    }
    return {
      spec,
      segments: buildSegments(spec.makesMistakes),
      lane: sectionEl.querySelector<HTMLElement>(`[data-typing-lane="${key}"]`),
      typedEl: sectionEl.querySelector<HTMLElement>(`[data-typing-typed="${key}"]`),
      statusEl: sectionEl.querySelector<HTMLElement>(`[data-typing-status="${key}"]`),
      progressBar: sectionEl.querySelector<HTMLElement>(`[data-typing-progress="${key}"]`),
      progressValue: sectionEl.querySelector<HTMLElement>(`[data-typing-progress-value="${key}"]`),
      fields,
      gauges
    };
  };

  const keys: TypistKey[] = ["a", "b"];
  const refs: Record<TypistKey, TypistRefs> = {
    a: buildRefs("a"),
    b: buildRefs("b")
  };

  const setText = (el: HTMLElement | null | undefined, value: string): void => {
    if (el) el.textContent = value;
  };
  const setGauge = (el: HTMLElement | null | undefined, percent: number): void => {
    if (el) el.style.width = `${Math.max(0, Math.min(100, percent))}%`;
  };

  const finalState = (makesMistakes: boolean): TypingState => {
    const mistakes = makesMistakes ? MISTAKE_TOTAL : 0;
    return {
      clean: PARAGRAPH_LENGTH,
      pendingWrong: null,
      rawTyped: PARAGRAPH_LENGTH + mistakes,
      mistakes,
      backspaces: mistakes,
      lastAction: "type"
    };
  };

  const stateAt = (key: TypistKey, progress: number, finished: boolean): TypingState => {
    const ref = refs[key];
    if (finished || progress >= 1) return finalState(ref.spec.makesMistakes);
    const p = Math.max(0, progress);
    const segments = ref.segments;
    let segment = segments[segments.length - 1];
    for (let i = 0; i < segments.length; i++) {
      if (p < segments[i].end) {
        segment = segments[i];
        break;
      }
    }
    const local = segment.end > segment.start ? (p - segment.start) / (segment.end - segment.start) : 1;
    if (segment.kind === "wrong") {
      const mistakes = segment.mistakesBefore + 1;
      return {
        clean: segment.index,
        pendingWrong: typoFor(PARAGRAPH[segment.index], segment.index),
        rawTyped: segment.index + mistakes,
        mistakes,
        backspaces: segment.mistakesBefore,
        lastAction: "wrong"
      };
    }
    if (segment.kind === "backspace") {
      const mistakes = segment.mistakesBefore + 1;
      return {
        clean: segment.index,
        pendingWrong: null,
        rawTyped: segment.index + mistakes,
        mistakes,
        backspaces: mistakes,
        lastAction: "backspace"
      };
    }
    const clean = segment.index + (local >= 0.4 ? 1 : 0);
    const mistakes = segment.mistakesBefore;
    return {
      clean,
      pendingWrong: null,
      rawTyped: clean + mistakes,
      mistakes,
      backspaces: mistakes,
      lastAction: "type"
    };
  };

  const renderTypedHtml = (state: TypingState): string => {
    const cleanText = escapeHtml(PARAGRAPH.slice(0, state.clean));
    const wrong = state.pendingWrong
      ? `<span class="typing-story-wrong">${escapeHtml(state.pendingWrong)}</span>`
      : "";
    return `${cleanText}${wrong}<span class="typing-story-caret" aria-hidden="true"></span>`;
  };

  const applyTypist = (key: TypistKey, progress: number, finished: boolean): void => {
    const ref = refs[key];
    const p = clamp01(progress);
    const state = stateAt(key, p, finished);
    const isDone = finished || state.clean >= PARAGRAPH_LENGTH;
    const cleanPercent = (state.clean / PARAGRAPH_LENGTH) * 100;
    const accuracy =
      state.rawTyped > 0 ? ((state.rawTyped - state.mistakes) / state.rawTyped) * 100 : 100;

    setText(ref.fields["time"], formatClock(p * RACE_SECONDS));
    setText(ref.fields["progress"], isDone ? "100% · Complete" : `${Math.round(cleanPercent)}%`);
    setText(ref.fields["raw"], String(state.rawTyped));
    setText(ref.fields["mistakes"], String(state.mistakes));
    setText(ref.fields["backspaces"], String(state.backspaces));
    setText(ref.fields["accuracy"], `${accuracy.toFixed(1)}%`);

    setGauge(ref.gauges["raw"], (state.rawTyped / MAX_RAW_TYPED) * 100);
    setGauge(ref.gauges["mistakes"], (state.mistakes / MISTAKE_TOTAL) * 100);
    setGauge(ref.gauges["accuracy"], accuracy);

    if (ref.typedEl) ref.typedEl.innerHTML = renderTypedHtml(state);
    setGauge(ref.progressBar, cleanPercent);
    setText(ref.progressValue, `${Math.round(cleanPercent)}%`);

    if (ref.statusEl) {
      if (isDone) ref.statusEl.textContent = ref.spec.doneText;
      else if (p <= 0) ref.statusEl.textContent = ref.spec.waitingText;
      else if (state.lastAction === "wrong") ref.statusEl.textContent = ref.spec.mistakeText;
      else if (state.lastAction === "backspace") ref.statusEl.textContent = ref.spec.correctingText;
      else ref.statusEl.textContent = ref.spec.typingText;
    }
    ref.lane?.classList.toggle("is-typing", p > 0 && !isDone);
    ref.lane?.classList.toggle("is-wrong", !isDone && state.lastAction === "wrong");
    ref.lane?.classList.toggle("is-backspace", !isDone && state.lastAction === "backspace");
    ref.lane?.classList.toggle("is-finished", isDone);
  };

  const writeReport = (): void => {
    const setReport = (key: string, value: string): void => {
      const el = sectionEl.querySelector<HTMLElement>(`[data-typing-report="${key}"]`);
      if (el) el.textContent = value;
    };
    const accuracyA = ((PARAGRAPH_LENGTH / (PARAGRAPH_LENGTH + MISTAKE_TOTAL)) * 100).toFixed(1);
    setReport("a-raw", String(PARAGRAPH_LENGTH + MISTAKE_TOTAL));
    setReport("b-raw", String(PARAGRAPH_LENGTH));
    setReport("a-mistakes", String(MISTAKE_TOTAL));
    setReport("b-mistakes", "0");
    setReport("a-backspaces", String(MISTAKE_TOTAL));
    setReport("b-backspaces", "0");
    setReport("a-accuracy", `${accuracyA}%`);
    setReport("b-accuracy", "100%");
    setReport("a-actions", String(PARAGRAPH_LENGTH + MISTAKE_TOTAL * 2));
    setReport("b-actions", String(PARAGRAPH_LENGTH));
  };

  const applyState = (progress: number, finished: boolean): void => {
    const p = clamp01(progress);
    setText(clockEl, formatClock(p * RACE_SECONDS));
    for (const key of keys) applyTypist(key, p, finished);
    stageEl.classList.toggle("is-finished", finished);
    reportEl?.classList.toggle("is-revealed", finished);
  };

  let rafId = 0;
  let animating = false;
  let played = false;

  const stopAnimation = (): void => {
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
    animating = false;
  };

  const finish = (): void => {
    stopAnimation();
    played = true;
    applyState(1, true);
  };

  const play = (): void => {
    if (reduceMotion) {
      finish();
      return;
    }
    stopAnimation();
    played = true;
    animating = true;
    applyState(0, false);
    const startTime = performance.now();
    const frame = (now: number): void => {
      const elapsed = now - startTime;
      const progress = clamp01(elapsed / RACE_DURATION_MS);
      if (progress >= 1) {
        finish();
        return;
      }
      applyState(progress, false);
      rafId = window.requestAnimationFrame(frame);
    };
    rafId = window.requestAnimationFrame(frame);
  };

  sectionEl.classList.add("is-enhanced");
  writeReport();
  applyState(reduceMotion ? 1 : 0, reduceMotion);

  if (replayButton) {
    replayButton.addEventListener("click", () => {
      if (reduceMotion) finish();
      else play();
    });
  }

  if (!reduceMotion && "IntersectionObserver" in window) {
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting && !played) {
            observer.disconnect();
            window.setTimeout(() => {
              if (!played) play();
            }, 350);
            break;
          }
        }
      },
      { threshold: 0.12 }
    );
    observer.observe(stageEl);
  } else if (!reduceMotion) {
    window.setTimeout(() => {
      if (!played) play();
    }, 350);
  }

  void animating;
})();
